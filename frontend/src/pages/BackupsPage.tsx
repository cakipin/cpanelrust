import { ChevronLeft, ChevronRight, HardDrive, Pencil, Play, Plus, RefreshCw, RotateCcw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type BackupRunItem, type BackupTargetItem } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export function BackupsPage({
  onToast,
}: {
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [targets, setTargets] = useState<BackupTargetItem[]>([]);
  const [runs, setRuns] = useState<BackupRunItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [formOpen, setFormOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [targetType, setTargetType] = useState<"local" | "s3" | "sftp">("local");
  const [endpoint, setEndpoint] = useState("/var/backups/cpanelrust");
  const [retention, setRetention] = useState(7);
  const [schedule, setSchedule] = useState("0 2 * * *");
  const [accessKeyId, setAccessKeyId] = useState("");
  const [credential, setCredential] = useState("");
  const [busy, setBusy] = useState(false);
  const [runningTargetId, setRunningTargetId] = useState<string | null>(null);
  const [delTarget, setDelTarget] = useState<BackupTargetItem | null>(null);
  const [delRun, setDelRun] = useState<BackupRunItem | null>(null);
  const [restoreRun, setRestoreRun] = useState<BackupRunItem | null>(null);
  const [runPage, setRunPage] = useState(1);
  const [restoreStats, setRestoreStats] = useState<{
    ok: number;
    fail: number;
    lastStatus: "ok" | "fail" | null;
    lastMsg: string;
  }>(() => {
    try {
      const raw = localStorage.getItem("cpanelrust_restore_stats");
      if (raw) {
        const parsed = JSON.parse(raw) as { ok?: number; fail?: number; lastStatus?: "ok" | "fail" | null; lastMsg?: string };
        return {
          ok: Number(parsed.ok || 0),
          fail: Number(parsed.fail || 0),
          lastStatus: parsed.lastStatus ?? null,
          lastMsg: String(parsed.lastMsg || ""),
        };
      }
    } catch {
      // ignore storage errors
    }
    return { ok: 0, fail: 0, lastStatus: null, lastMsg: "" };
  });
  const PAGE_SIZE = 10;

  function recordRestoreStat(ok: boolean, msg: string) {
    setRestoreStats((prev) => {
      const next = {
        ok: prev.ok + (ok ? 1 : 0),
        fail: prev.fail + (ok ? 0 : 1),
        lastStatus: (ok ? "ok" : "fail") as "ok" | "fail",
        lastMsg: msg,
      };
      try {
        localStorage.setItem("cpanelrust_restore_stats", JSON.stringify(next));
      } catch {
        // ignore storage errors
      }
      return next;
    });
  }

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [tRes, rRes] = await Promise.all([api.backupTargetsList(), api.backupRunsList()]);
      setTargets(tRes.items);
      setRuns(rRes.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat konfigurasi backup");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleCreateTarget(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const finalCredential =
        targetType === "s3"
          ? accessKeyId.trim() || credential.trim()
            ? JSON.stringify({
                access_key_id: accessKeyId.trim(),
                secret_access_key: credential.trim(),
              })
            : undefined
          : credential.trim() || undefined;
      const payload = {
        name: name.trim(),
        target_type: targetType,
        endpoint: endpoint.trim(),
        retention_days: retention,
        schedule_cron: schedule.trim(),
        credential: finalCredential,
      };
      if (editingId) {
        await api.backupTargetUpdate(editingId, payload);
        onToast("success", `Backup target ${name} berhasil diperbarui.`);
      } else {
        await api.backupTargetCreate(payload);
        onToast("success", `Backup target ${name} berhasil ditambahkan.`);
      }
      setName("");
      setAccessKeyId("");
      setCredential("");
      setEditingId(null);
      setFormOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat target backup");
    } finally {
      setBusy(false);
    }
  }

  async function handleRunBackup(target: BackupTargetItem) {
    setBusy(true);
    setRunningTargetId(target.id);
    try {
      const res = await api.backupRunTrigger(target.id);
      onToast("success", `Backup ${target.name} selesai (SHA-256: ${res.sha256_manifest.slice(0, 12)}...).`);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menjalankan backup");
    } finally {
      setRunningTargetId(null);
      setBusy(false);
      await load();
    }
  }

  async function confirmDelete() {
    if (!delTarget) return;
    setBusy(true);
    try {
      await api.backupTargetDelete(delTarget.id);
      onToast("info", `Target backup ${delTarget.name} dihapus.`);
      setDelTarget(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus target");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDeleteRun() {
    if (!delRun) return;
    setBusy(true);
    try {
      await api.backupRunDelete(delRun.id);
      onToast("info", "Riwayat backup berhasil dihapus.");
      setDelRun(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus riwayat backup");
    } finally {
      setBusy(false);
    }
  }

  async function confirmRestoreRun() {
    if (!restoreRun) return;
    setBusy(true);
    try {
      const res = await api.backupRunRestore(restoreRun.id);
      if (!res.ok) {
        const msg = res.message || "Restore gagal.";
        recordRestoreStat(false, msg);
        onToast("error", msg);
        setRestoreRun(null);
        return;
      }
      const msg = res.message || "Backup berhasil di-restore.";
      recordRestoreStat(true, msg);
      onToast("success", msg);
      setRestoreRun(null);
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Gagal melakukan restore backup";
      recordRestoreStat(false, msg);
      onToast("error", msg);
    } finally {
      setBusy(false);
    }
  }

  const backupTotal = runs.length;
  const backupOk = runs.filter((r) => r.status === "succeeded").length;
  const backupPct = backupTotal > 0 ? Math.round((backupOk / backupTotal) * 100) : null;
  const restoreTotal = restoreStats.ok + restoreStats.fail;
  const restorePct = restoreTotal > 0 ? Math.round((restoreStats.ok / restoreTotal) * 100) : null;
  const pctColor = (pct: number | null) =>
    pct === null
      ? "var(--text-muted)"
      : pct >= 90
      ? "var(--status-safe)"
      : pct >= 50
      ? "var(--status-warn)"
      : "var(--status-danger)";

  const totalRunPages = Math.max(1, Math.ceil(runs.length / PAGE_SIZE));
  const safeRunPage = Math.min(runPage, totalRunPages);
  const pagedRuns = runs.slice((safeRunPage - 1) * PAGE_SIZE, safeRunPage * PAGE_SIZE);

  if (loading && targets.length === 0 && runs.length === 0) return <SkeletonCard rows={5} />;
  if (error && targets.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Automated Backups terjadwal (Local / S3 / SFTP) dengan verifikasi manifest SHA-256.
        </p>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void load()}
            className="h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-sm cursor-pointer"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} /> Refresh
          </button>
          <button
            type="button"
            onClick={() => {
              if (formOpen && editingId) {
                setEditingId(null);
                setName("");
                setTargetType("local");
                setEndpoint("/var/backups/cpanelrust");
                setRetention(7);
                setSchedule("0 2 * * *");
                setAccessKeyId("");
                setCredential("");
              } else {
                setEditingId(null);
                setFormOpen((v) => !v);
              }
            }}
            className="h-10 px-4 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Add Backup Target
          </button>
        </div>
      </div>

      {formOpen && (
        <form
          onSubmit={(e) => void handleCreateTarget(e)}
          className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          <div className="md:col-span-2 flex flex-wrap items-center justify-between gap-2 pb-1">
            <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Preset cepat penyimpanan offsite:
            </span>
            <button
              type="button"
              onClick={() => {
                setName("cloudflare-r2");
                setTargetType("s3");
                setEndpoint("https://<ACCOUNT_ID>.r2.cloudflarestorage.com/cpanelrust-backups");
                onToast("info", "Preset Cloudflare R2 diterapkan — ganti <ACCOUNT_ID> dengan Account ID Anda.");
              }}
              className="h-8 px-3 rounded-lg border text-xs font-medium cursor-pointer"
              style={{ borderColor: "var(--accent-primary)", color: "var(--accent-primary)" }}
            >
              ☁ Preset Cloudflare R2 (10 GB Gratis · 0 Egress)
            </button>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Nama Target</label>
            <input
              type="text"
              required
              placeholder="daily-s3"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Tipe Storage</label>
            <select
              value={targetType}
              onChange={(e) => setTargetType(e.target.value as "local" | "s3" | "sftp")}
              className="w-full h-11 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="local">Local Disk</option>
              <option value="s3">S3 / R2 / Wasabi</option>
              <option value="sftp">Remote SFTP</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Endpoint / Bucket / Path</label>
            <input
              type="text"
              required
              value={endpoint}
              onChange={(e) => setEndpoint(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium mb-1">Simpan Maks (versi)</label>
              <input
                type="number"
                min={1}
                max={365}
                value={retention}
                onChange={(e) => setRetention(Number(e.target.value))}
                className="w-full h-11 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Jadwal Cron</label>
              <input
                type="text"
                required
                value={schedule}
                onChange={(e) => setSchedule(e.target.value)}
                className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
          </div>
          {targetType === "s3" && (
            <>
              <div>
                <label className="block text-xs font-medium mb-1">
                  R2 / S3 Access Key ID {editingId ? "(kosongkan jika tidak diubah)" : "(dienkripsi di DB)"}
                </label>
                <input
                  type="text"
                  required={!editingId}
                  placeholder={editingId ? "Biarkan kosong untuk mempertahankan kunci lama" : "Contoh: 8a1b2c3d4e5f..."}
                  value={accessKeyId}
                  onChange={(e) => setAccessKeyId(e.target.value)}
                  className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">
                  R2 / S3 Secret Access Key {editingId ? "(kosongkan jika tidak diubah)" : "(dienkripsi di DB)"}
                </label>
                <PasswordInput
                  allowGenerate={false}
                  placeholder={editingId ? "Biarkan kosong untuk mempertahankan kunci lama" : "Secret Access Key Cloudflare R2 / S3"}
                  value={credential}
                  onChange={setCredential}
                  onCopied={() => onToast("success", "Secret Key disalin.")}
                />
              </div>
            </>
          )}
          {targetType === "sftp" && (
            <div className="md:col-span-2">
              <label className="block text-xs font-medium mb-1">SFTP Password / Key (dienkripsi di DB)</label>
              <PasswordInput
                allowGenerate={false}
                placeholder="SFTP Password"
                value={credential}
                onChange={setCredential}
                onCopied={() => onToast("success", "Kredensial disalin.")}
              />
            </div>
          )}
          <div className="md:col-span-2 flex justify-end gap-2">
            <button
              type="button"
              onClick={() => {
                setFormOpen(false);
                setEditingId(null);
              }}
              className="h-10 px-4 rounded-lg border text-sm cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
            >
              Batal
            </button>
            <button
              type="submit"
              disabled={busy}
              className="h-10 px-5 rounded-lg text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              {editingId ? "Simpan Perubahan" : "Simpan Target"}
            </button>
          </div>
        </form>
      )}

      {targets.length === 0 ? (
        <EmptyState
          icon={<HardDrive className="w-6 h-6" />}
          title="Belum ada target backup"
          description="Tambahkan target Lokal, S3, atau SFTP untuk menjadwalkan backup otomatis."
        />
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {targets.map((t) => (
            <div
              key={t.id}
              className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div className="space-y-1 min-w-0">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-sm">{t.name}</span>
                  <StatusBadge label={t.target_type.toUpperCase()} tone="ok" />
                  <StatusBadge label={`Keep ${t.retention_days} versi`} />
                </div>
                <p className="text-xs font-mono truncate" style={{ color: "var(--text-muted)" }}>
                  {t.endpoint} • cron: {t.schedule_cron}
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleRunBackup(t)}
                  className="h-9 px-3 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-60"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  {runningTargetId === t.id ? (
                    <>
                      <RefreshCw className="w-3.5 h-3.5 animate-spin" /> Menjalankan...
                    </>
                  ) : (
                    <>
                      <Play className="w-3.5 h-3.5" /> Run Now
                    </>
                  )}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => {
                    setEditingId(t.id);
                    setName(t.name);
                    setTargetType(t.target_type as "local" | "s3" | "sftp");
                    setEndpoint(t.endpoint);
                    setRetention(t.retention_days);
                    setSchedule(t.schedule_cron);
                    setAccessKeyId("");
                    setCredential("");
                    setFormOpen(true);
                  }}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <Pencil className="w-3.5 h-3.5" /> Edit
                </button>
                <button
                  type="button"
                  onClick={() => setDelTarget(t)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                >
                  <Trash2 className="w-3.5 h-3.5" /> Hapus
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Indikator Persentase Sukses Backup & Restore */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div
          className="rounded-xl border p-4 space-y-2.5"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Tingkat Sukses Backup
            </span>
            <span className="text-lg font-bold tabular-nums" style={{ color: pctColor(backupPct) }}>
              {backupPct !== null ? `${backupPct}%` : "—"}
            </span>
          </div>
          <div className="h-2 w-full rounded-full overflow-hidden" style={{ background: "var(--bg-canvas)" }}>
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{
                width: `${backupPct ?? 0}%`,
                background: pctColor(backupPct),
              }}
            />
          </div>
          <p className="text-[11px]" style={{ color: "var(--text-muted)" }}>
            {backupTotal > 0
              ? `${backupOk} sukses dari ${backupTotal} eksekusi (${backupTotal - backupOk} gagal)`
              : "Belum ada riwayat eksekusi backup."}
          </p>
        </div>

        <div
          className="rounded-xl border p-4 space-y-2.5"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Tingkat Sukses Restore
            </span>
            <span className="text-lg font-bold tabular-nums" style={{ color: pctColor(restorePct) }}>
              {restorePct !== null ? `${restorePct}%` : "—"}
            </span>
          </div>
          <div className="h-2 w-full rounded-full overflow-hidden" style={{ background: "var(--bg-canvas)" }}>
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{
                width: `${restorePct ?? 0}%`,
                background: pctColor(restorePct),
              }}
            />
          </div>
          <p className="text-[11px] break-words" style={{ color: "var(--text-muted)" }}>
            {restoreTotal > 0
              ? `${restoreStats.ok} sukses dari ${restoreTotal} percobaan (${restoreStats.fail} gagal)`
              : "Belum ada percobaan restore pada sesi browser ini."}
          </p>
          {restoreStats.lastMsg && (
            <p
              className="text-[11px] font-mono break-words line-clamp-2"
              style={{
                color: restoreStats.lastStatus === "ok" ? "var(--status-safe)" : "var(--status-danger)",
              }}
              title={restoreStats.lastMsg}
            >
              {restoreStats.lastMsg}
            </p>
          )}
        </div>
      </div>

      <div
        className="rounded-xl border overflow-hidden"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="px-4 py-3 border-b flex items-center justify-between gap-2" style={{ borderColor: "var(--border-subtle)" }}>
          <h2 className="text-sm font-semibold">Riwayat Eksekusi Backup</h2>
          {runs.length > 0 && (
            <span className="text-xs" style={{ color: "var(--text-muted)" }}>
              Total {runs.length} riwayat
            </span>
          )}
        </div>
        {runs.length === 0 ? (
          <p className="p-4 text-xs" style={{ color: "var(--text-muted)" }}>
            Belum ada riwayat backup. Klik &quot;Run Now&quot; pada salah satu target di atas.
          </p>
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                    <th className="py-2.5 px-4 font-medium">Target</th>
                    <th className="py-2.5 px-3 font-medium">Status</th>
                    <th className="py-2.5 px-3 font-medium">Ringkasan</th>
                    <th className="py-2.5 px-3 font-medium">SHA-256 Manifest</th>
                    <th className="py-2.5 px-3 font-medium">Waktu</th>
                    <th className="py-2.5 px-4 font-medium text-right">Aksi</th>
                  </tr>
                </thead>
                <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                  {pagedRuns.map((r) => (
                    <tr key={r.id}>
                      <td className="py-2.5 px-4 font-medium whitespace-nowrap">{r.target_name}</td>
                      <td className="py-2.5 px-3">
                        <StatusBadge label={r.status} tone={r.status === "succeeded" ? "ok" : "warn"} />
                      </td>
                      <td className="py-2.5 px-3 font-mono max-w-md" style={{ color: "var(--text-secondary)" }}>
                        <div className="line-clamp-2 break-words" title={r.notes}>
                          {r.notes} ({r.size_bytes} B)
                        </div>
                      </td>
                      <td className="py-2.5 px-3 font-mono whitespace-nowrap" style={{ color: "var(--text-muted)" }}>
                        {r.sha256_manifest ? `${r.sha256_manifest.slice(0, 16)}…` : "—"}
                      </td>
                      <td className="py-2.5 px-3 whitespace-nowrap" style={{ color: "var(--text-muted)" }}>
                        {new Date(r.created_at).toLocaleString("id-ID")}
                      </td>
                      <td className="py-2.5 px-4 whitespace-nowrap text-right">
                        <div className="inline-flex items-center gap-1.5">
                          {r.status === "succeeded" && (
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => setRestoreRun(r)}
                              className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 text-xs font-medium cursor-pointer disabled:opacity-50"
                              style={{ borderColor: "var(--accent-primary)", color: "var(--accent-primary)" }}
                              title="Restore arsip backup ini (verifikasi SHA-256)"
                            >
                              <RotateCcw className="w-3.5 h-3.5" /> Restore
                            </button>
                          )}
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => setDelRun(r)}
                            className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 text-xs cursor-pointer disabled:opacity-50"
                            style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                            title="Hapus baris riwayat ini"
                          >
                            <Trash2 className="w-3.5 h-3.5" /> Hapus
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {totalRunPages > 1 && (
              <div
                className="px-4 py-3 border-t flex items-center justify-between gap-2 text-xs"
                style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                <span>
                  Halaman {safeRunPage} dari {totalRunPages}
                </span>
                <div className="inline-flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={safeRunPage <= 1}
                    onClick={() => setRunPage((p) => Math.max(1, p - 1))}
                    className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 cursor-pointer disabled:opacity-40"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <ChevronLeft className="w-3.5 h-3.5" /> Prev
                  </button>
                  <button
                    type="button"
                    disabled={safeRunPage >= totalRunPages}
                    onClick={() => setRunPage((p) => Math.min(totalRunPages, p + 1))}
                    className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 cursor-pointer disabled:opacity-40"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    Next <ChevronRight className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            )}
          </>
        )}
      </div>

      <ConfirmModal
        open={delTarget != null}
        title={`Hapus target backup ${delTarget?.name ?? ""}?`}
        description="Target backup, riwayat run terkait, dan kredensial terenkripsinya akan dihapus."
        confirmLabel="Hapus Target"
        busy={busy}
        onCancel={() => setDelTarget(null)}
        onConfirm={confirmDelete}
      />

      <ConfirmModal
        open={delRun != null}
        title="Hapus riwayat eksekusi backup?"
        description="Baris riwayat ini akan dihapus dari daftar log panel (file arsip di Cloudflare R2/disk tidak ikut dihapus)."
        confirmLabel="Hapus Riwayat"
        busy={busy}
        onCancel={() => setDelRun(null)}
        onConfirm={confirmDeleteRun}
      />

      <ConfirmModal
        open={restoreRun != null}
        title={`Restore backup dari ${restoreRun?.target_name ?? ""}?`}
        description="Arsip akan diunduh, diverifikasi SHA-256, lalu menimpa database MariaDB/PostgreSQL dan file /var/www ke kondisi pada waktu backup ini. Pastikan Anda sudah siap."
        confirmLabel="Ya, Restore Sekarang"
        busy={busy}
        onCancel={() => setRestoreRun(null)}
        onConfirm={confirmRestoreRun}
      />
    </div>
  );
}
