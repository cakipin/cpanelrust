import {
  Ban,
  ChevronLeft,
  ChevronRight,
  Play,
  RefreshCw,
  Save,
  Settings2,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import {
  api,
  type AiAuditConfigStatus,
  type AiAuditFinding,
  type AiAuditRunItem,
} from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

const PAGE_SIZE = 5;

export function AiSecurityAuditTab({
  onToast,
}: {
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [cfg, setCfg] = useState<AiAuditConfigStatus | null>(null);
  const [runs, setRuns] = useState<AiAuditRunItem[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [running, setRunning] = useState(false);
  const [savingCfg, setSavingCfg] = useState(false);
  const [cfgOpen, setCfgOpen] = useState(false);

  const [accountIdInput, setAccountIdInput] = useState("");
  const [tokenInput, setTokenInput] = useState("");
  const [modelInput, setModelInput] = useState("@cf/meta/llama-3.1-8b-instruct-fast");

  const [banCandidate, setBanCandidate] = useState<{ ip: string; reason: string } | null>(null);
  const [delCandidate, setDelCandidate] = useState<AiAuditRunItem | null>(null);
  const [modalBusy, setModalBusy] = useState(false);
  const [page, setPage] = useState(1);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [cRes, rRes] = await Promise.all([api.aiAuditConfigGet(), api.aiAuditRunsList()]);
      setCfg(cRes);
      setModelInput(cRes.model);
      setRuns(rRes.items);
      if (rRes.items.length > 0) {
        setSelectedId((prev) =>
          prev && rRes.items.some((x) => x.id === prev) ? prev : rRes.items[0].id,
        );
      } else {
        setSelectedId(null);
      }
      if (!cRes.configured) {
        setCfgOpen(true);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat AI Security Audit");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleSaveConfig(e: FormEvent) {
    e.preventDefault();
    setSavingCfg(true);
    try {
      await api.aiAuditConfigSave({
        account_id: accountIdInput.trim() || undefined,
        ai_api_token: tokenInput.trim() || undefined,
        model: modelInput,
      });
      setAccountIdInput("");
      setTokenInput("");
      setCfgOpen(false);
      onToast("success", "Konfigurasi Cloudflare Workers AI berhasil disimpan.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan konfigurasi Workers AI");
    } finally {
      setSavingCfg(false);
    }
  }

  async function handleClearDedicatedToken() {
    setSavingCfg(true);
    try {
      await api.aiAuditConfigSave({
        clear_dedicated_token: true,
        model: modelInput,
      });
      onToast("info", "Token khusus Workers AI dihapus (kembali memakai token Cloudflare Edge).");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mereset token");
    } finally {
      setSavingCfg(false);
    }
  }

  async function handleRunAudit() {
    setRunning(true);
    try {
      const created = await api.aiAuditTrigger();
      onToast("success", `AI Security Audit selesai — Skor Keamanan: ${created.score}/100`);
      await load();
      setSelectedId(created.id);
    } catch (err) {
      onToast(
        "error",
        err instanceof Error
          ? err.message
          : "Gagal menjalankan AI Security Audit via Cloudflare Workers AI",
      );
    } finally {
      setRunning(false);
    }
  }

  async function confirmBanIp() {
    if (!banCandidate) return;
    setModalBusy(true);
    try {
      await api.securityIpsBan(banCandidate.ip, banCandidate.reason);
      onToast("success", `IP ${banCandidate.ip} berhasil diblokir ke UFW & Nginx IPS.`);
      setBanCandidate(null);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memblokir IP");
    } finally {
      setModalBusy(false);
    }
  }

  async function confirmDeleteRun() {
    if (!delCandidate) return;
    setModalBusy(true);
    try {
      await api.aiAuditDelete(delCandidate.id);
      onToast("info", "Riwayat AI Security Audit dihapus.");
      setDelCandidate(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus riwayat audit");
    } finally {
      setModalBusy(false);
    }
  }

  if (loading && !cfg) return <SkeletonCard rows={5} />;
  if (error && !cfg) return <ErrorState message={error} onRetry={() => void load()} />;

  const activeRun = runs.find((r) => r.id === selectedId) ?? runs[0] ?? null;
  const totalPages = Math.max(1, Math.ceil(runs.length / PAGE_SIZE));
  const safePage = Math.min(page, totalPages);
  const pagedRuns = runs.slice((safePage - 1) * PAGE_SIZE, safePage * PAGE_SIZE);

  function scoreVisual(score: number) {
    if (score >= 80) {
      return {
        label: "Aman",
        color: "var(--status-safe)",
        bg: "var(--status-safe-bg)",
        border: "var(--status-safe-border)",
      };
    }
    if (score >= 55) {
      return {
        label: "Waspada",
        color: "var(--status-warn)",
        bg: "var(--status-warn-bg)",
        border: "var(--status-warn-border)",
      };
    }
    return {
      label: "Bahaya",
      color: "var(--status-danger)",
      bg: "var(--status-danger-bg)",
      border: "var(--status-danger-border)",
    };
  }

  function severityBadgeStyle(sev: string) {
    const s = sev.toLowerCase();
    if (s === "critical" || s === "high") {
      return {
        color: "var(--status-danger)",
        background: "var(--status-danger-bg)",
        borderColor: "var(--status-danger-border)",
      };
    }
    if (s === "medium") {
      return {
        color: "var(--status-warn)",
        background: "var(--status-warn-bg)",
        borderColor: "var(--status-warn-border)",
      };
    }
    return {
      color: "var(--status-safe)",
      background: "var(--status-safe-bg)",
      borderColor: "var(--status-safe-border)",
    };
  }

  return (
    <div className="space-y-5">
      {/* Header Bar */}
      <div
        className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <Sparkles className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-base font-semibold">
              AI Security Audit (Cloudflare Workers AI · 0% Beban CPU/RAM VPS)
            </h2>
            <StatusBadge
              label={cfg?.configured ? "Workers AI Ready" : "Perlu Konfigurasi"}
              tone={cfg?.configured ? "ok" : "warn"}
            />
          </div>
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Memindai log Nginx/WAF, UFW, SSH, SSL, dan anomali file web secara lokal lalu menganalisisnya via Cloudflare Workers AI (bebas bocor secret/PII).
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setCfgOpen((v) => !v)}
            className="min-h-10 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          >
            <Settings2 className="w-4 h-4" />
            Pengaturan AI
          </button>
          <button
            type="button"
            disabled={running || !cfg?.configured}
            onClick={() => void handleRunAudit()}
            className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-semibold cursor-pointer disabled:opacity-60 active:scale-[0.98]"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            {running ? (
              <>
                <RefreshCw className="w-4 h-4 animate-spin" /> Menganalisis via Cloudflare AI...
              </>
            ) : (
              <>
                <Play className="w-4 h-4" /> Jalankan AI Audit
              </>
            )}
          </button>
        </div>
      </div>

      {/* Collapsible Config Form */}
      {cfgOpen && cfg && (
        <form
          onSubmit={(e) => void handleSaveConfig(e)}
          className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-3 gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          <div className="md:col-span-3 flex flex-wrap items-center justify-between gap-2">
            <div className="text-xs space-x-2" style={{ color: "var(--text-secondary)" }}>
              <span>Account ID:</span>
              <code className="font-mono">{cfg.account_id_masked || "(belum diisi)"}</code>
              <span>• Sumber Token:</span>
              <span className="font-medium">
                {cfg.has_dedicated_ai_token
                  ? "Dedicated Workers AI Token (AES-256-GCM)"
                  : cfg.has_shared_cf_token
                    ? "Reuse Token Cloudflare Edge"
                    : "Belum ada token"}
              </span>
            </div>
            {cfg.has_dedicated_ai_token && (
              <button
                type="button"
                disabled={savingCfg}
                onClick={() => void handleClearDedicatedToken()}
                className="text-xs underline cursor-pointer"
                style={{ color: "var(--text-secondary)" }}
              >
                Hapus Token Khusus (Pakai Token Edge)
              </button>
            )}
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">
              Cloudflare Account ID {cfg.account_id_masked ? "(kosongkan bila tetap)" : "(wajib 32 hex)"}
            </label>
            <input
              type="text"
              placeholder={cfg.account_id_masked || "Contoh: 792f338327ff1589cd6f1ff196d0e5bb"}
              value={accountIdInput}
              onChange={(e) => setAccountIdInput(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-xs font-mono"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-strong)",
                color: "var(--text-primary)",
              }}
            />
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">Model Cloudflare Workers AI</label>
            <select
              value={modelInput}
              onChange={(e) => setModelInput(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-xs"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-strong)",
                color: "var(--text-primary)",
              }}
            >
              {cfg.available_models.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">
              Workers AI API Token (opsional · izin Account → Workers AI: Read)
            </label>
            <PasswordInput
              allowGenerate={false}
              placeholder={
                cfg.has_dedicated_ai_token || cfg.has_shared_cf_token
                  ? "Biarkan kosong untuk memakai token tersimpan"
                  : "Paste Cloudflare API Token (Workers AI: Read)"
              }
              value={tokenInput}
              onChange={setTokenInput}
              onCopied={() => onToast("info", "Token disalin.")}
            />
          </div>

          <div className="md:col-span-3 flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setCfgOpen(false)}
              className="h-10 px-4 rounded-lg border text-xs cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
            >
              Tutup
            </button>
            <button
              type="submit"
              disabled={savingCfg}
              className="h-10 px-5 rounded-lg inline-flex items-center gap-1.5 text-xs font-semibold cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Save className="w-3.5 h-3.5" /> Simpan Pengaturan AI
            </button>
          </div>
        </form>
      )}

      {/* Active Audit Report */}
      {!activeRun ? (
        <EmptyState
          icon={<ShieldCheck className="w-6 h-6" />}
          title="Belum Ada Laporan AI Security Audit"
          description="Pastikan Account ID & Token Cloudflare (dengan izin Account → Workers AI: Read) sudah tersimpan, lalu klik 'Jalankan AI Audit'."
        />
      ) : (
        <div className="space-y-4">
          <div
            className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-4 gap-4 items-center"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            {(() => {
              const sv = scoreVisual(activeRun.score);
              return (
                <div
                  className="rounded-xl border p-4 text-center space-y-1.5"
                  style={{ background: sv.bg, borderColor: sv.border }}
                >
                  <p className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    Security Posture Score
                  </p>
                  <p className="text-3xl font-bold font-mono" style={{ color: sv.color }}>
                    {activeRun.score}
                    <span className="text-sm font-normal" style={{ color: "var(--text-muted)" }}>
                      /100
                    </span>
                  </p>
                  <span
                    className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-semibold border"
                    style={{
                      background: "var(--bg-surface)",
                      borderColor: sv.border,
                      color: sv.color,
                    }}
                  >
                    <span
                      className="w-2 h-2 rounded-full"
                      style={{ background: sv.color }}
                      aria-hidden="true"
                    />
                    {sv.label}
                  </span>
                </div>
              );
            })()}

            <div className="md:col-span-3 space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="font-mono" style={{ color: "var(--text-muted)" }}>
                  Model: {activeRun.model} • {activeRun.duration_ms} ms
                </span>
                <span style={{ color: "var(--text-muted)" }}>
                  {new Date(activeRun.created_at).toLocaleString("id-ID")}
                </span>
              </div>
              <p className="text-sm leading-relaxed" style={{ color: "var(--text-primary)" }}>
                {activeRun.summary}
              </p>
              <div className="flex flex-wrap gap-2 pt-1 text-xs">
                <StatusBadge
                  label={`Temuan: ${Array.isArray(activeRun.findings) ? activeRun.findings.length : 0}`}
                  tone="neutral"
                />
                <span
                  className="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-medium border"
                  style={
                    activeRun.signals_summary?.ufw_active
                      ? {
                          color: "var(--status-safe)",
                          background: "var(--status-safe-bg)",
                          borderColor: "var(--status-safe-border)",
                        }
                      : {
                          color: "var(--status-danger)",
                          background: "var(--status-danger-bg)",
                          borderColor: "var(--status-danger-border)",
                        }
                  }
                >
                  UFW: {activeRun.signals_summary?.ufw_active ? "ON" : "OFF"}
                </span>
                <StatusBadge
                  label={`SSH Fail 24h: ${String(activeRun.signals_summary?.ssh_failed_logins_24h ?? 0)}`}
                  tone="neutral"
                />
                <StatusBadge
                  label={`Panel Fail 24h: ${String(activeRun.signals_summary?.panel_failed_auth_24h ?? 0)}`}
                  tone="neutral"
                />
              </div>
            </div>
          </div>

          {/* Findings Cards */}
          <div className="space-y-3">
            {Array.isArray(activeRun.findings) && activeRun.findings.length > 0 ? (
              activeRun.findings.map((f: AiAuditFinding, idx: number) => (
                <div
                  key={`${activeRun.id}-${idx}`}
                  className="rounded-xl border p-4 flex flex-col md:flex-row md:items-center justify-between gap-3"
                  style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
                >
                  <div className="space-y-1.5 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-semibold border"
                        style={severityBadgeStyle(f.severity)}
                      >
                        {f.severity.toUpperCase()}
                      </span>
                      <StatusBadge label={f.category} tone="neutral" />
                      <h3 className="text-sm font-semibold">{f.title}</h3>
                    </div>
                    <p className="text-xs font-mono break-words" style={{ color: "var(--text-muted)" }}>
                      Bukti: {f.evidence}
                    </p>
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      Rekomendasi: {f.recommendation}
                    </p>
                  </div>

                  {f.suggested_ban_ip && (
                    <button
                      type="button"
                      onClick={() =>
                        setBanCandidate({
                          ip: f.suggested_ban_ip!,
                          reason: `AI Audit: ${f.title}`.slice(0, 120),
                        })
                      }
                      className="h-9 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-semibold shrink-0 cursor-pointer"
                      style={{
                        borderColor: "var(--accent-primary)",
                        color: "var(--accent-primary)",
                        background: "var(--bg-canvas)",
                      }}
                    >
                      <Ban className="w-3.5 h-3.5" /> Blokir {f.suggested_ban_ip} ke IPS
                    </button>
                  )}
                </div>
              ))
            ) : (
              <div
                className="rounded-xl border p-4 text-xs"
                style={{
                  background: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                  color: "var(--text-secondary)",
                }}
              >
                Tidak ditemukan anomali keamanan signifikan pada pemeriksaan ini.
              </div>
            )}
          </div>
        </div>
      )}

      {/* Audit History Table with Pagination */}
      {runs.length > 0 && (
        <div
          className="rounded-xl border overflow-hidden"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div
            className="px-4 py-3 border-b flex items-center justify-between"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <h3 className="text-sm font-semibold">Riwayat AI Security Audit ({runs.length})</h3>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs border-collapse">
              <thead>
                <tr
                  className="border-b"
                  style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
                >
                  <th className="py-2.5 px-4 font-medium">Waktu</th>
                  <th className="py-2.5 px-3 font-medium">Skor</th>
                  <th className="py-2.5 px-3 font-medium">Ringkasan</th>
                  <th className="py-2.5 px-3 font-medium">Model</th>
                  <th className="py-2.5 px-4 font-medium text-right">Aksi</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                {pagedRuns.map((r) => (
                  <tr
                    key={r.id}
                    onClick={() => setSelectedId(r.id)}
                    className="cursor-pointer"
                    style={{
                      background: r.id === activeRun?.id ? "var(--bg-canvas)" : "transparent",
                    }}
                  >
                    <td className="py-2.5 px-4 whitespace-nowrap" style={{ color: "var(--text-muted)" }}>
                      {new Date(r.created_at).toLocaleString("id-ID")}
                    </td>
                    <td className="py-2.5 px-3 font-mono font-semibold">
                      <StatusBadge label={`${r.score}/100`} tone={r.score >= 80 ? "ok" : "warn"} />
                    </td>
                    <td className="py-2.5 px-3 max-w-md">
                      <div className="line-clamp-1" title={r.summary}>
                        {r.summary}
                      </div>
                    </td>
                    <td className="py-2.5 px-3 font-mono whitespace-nowrap" style={{ color: "var(--text-muted)" }}>
                      {r.model.replace("@cf/", "")}
                    </td>
                    <td className="py-2.5 px-4 text-right whitespace-nowrap">
                      <button
                        type="button"
                        onClick={(ev) => {
                          ev.stopPropagation();
                          setDelCandidate(r);
                        }}
                        className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 cursor-pointer"
                        style={{
                          borderColor: "var(--border-strong)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        <Trash2 className="w-3.5 h-3.5" /> Hapus
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {totalPages > 1 && (
            <div
              className="px-4 py-2.5 border-t flex items-center justify-between text-xs"
              style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <span>
                Halaman {safePage} dari {totalPages}
              </span>
              <div className="inline-flex gap-1.5">
                <button
                  type="button"
                  disabled={safePage <= 1}
                  onClick={() => setPage((p) => Math.max(1, p - 1))}
                  className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 cursor-pointer disabled:opacity-40"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <ChevronLeft className="w-3.5 h-3.5" /> Prev
                </button>
                <button
                  type="button"
                  disabled={safePage >= totalPages}
                  onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                  className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1 cursor-pointer disabled:opacity-40"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  Next <ChevronRight className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      <ConfirmModal
        open={banCandidate != null}
        title={`Blokir IP ${banCandidate?.ip ?? ""} ke IPS?`}
        description="IP penyerang ini akan segera dimasukkan ke daftar blokir UFW & Nginx IPS (serta disinkronkan ke Cloudflare Edge bila aktif)."
        confirmLabel="Ya, Blokir IP"
        busy={modalBusy}
        onCancel={() => setBanCandidate(null)}
        onConfirm={() => void confirmBanIp()}
      />

      <ConfirmModal
        open={delCandidate != null}
        title="Hapus laporan AI Security Audit ini?"
        description="Baris riwayat laporan audit yang dipilih akan dihapus permanen dari database panel."
        confirmLabel="Hapus Laporan"
        busy={modalBusy}
        onCancel={() => setDelCandidate(null)}
        onConfirm={() => void confirmDeleteRun()}
      />
    </div>
  );
}
