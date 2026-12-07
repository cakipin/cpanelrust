import { KeyRound, Lock, Plus, RefreshCw, Save, Shield, Trash2, UserPlus } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type SiteFtpUserItem } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export function SiteSecurityTab({
  siteId,
  domain,
  onToast,
}: {
  siteId: string;
  domain: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  const [basicEnabled, setBasicEnabled] = useState(false);
  const [basicUser, setBasicUser] = useState("");
  const [basicPassword, setBasicPassword] = useState("");
  const [hasPassword, setHasPassword] = useState(false);
  const [ipsText, setIpsText] = useState("");
  const [botsText, setBotsText] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const cfg = await api.siteSecurityGet(siteId);
      setBasicEnabled(cfg.basic_auth_enabled);
      setBasicUser(cfg.basic_auth_user);
      setHasPassword(cfg.has_basic_auth_password);
      setBasicPassword("");
      setIpsText(cfg.blocked_ips.join("\n"));
      setBotsText(cfg.blocked_bots.join("\n"));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat pengaturan keamanan site");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleSave(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      const blocked_ips = ipsText
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean);
      const blocked_bots = botsText
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean);
      await api.siteSecurityUpdate(siteId, {
        basic_auth_enabled: basicEnabled,
        basic_auth_user: basicUser.trim(),
        basic_auth_password: basicPassword ? basicPassword : undefined,
        blocked_ips,
        blocked_bots,
      });
      onToast("success", `Keamanan per-site ${domain} disinkronkan.`);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan pengaturan keamanan");
    } finally {
      setSaving(false);
    }
  }

  if (loading) return <SkeletonCard rows={5} />;
  if (error) return <ErrorState message={error} onRetry={load} />;

  return (
    <form onSubmit={(e) => void handleSave(e)} className="space-y-5">
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Lock className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-base font-semibold">Basic Authentication</h2>
          </div>
          <label className="inline-flex items-center gap-2 text-sm cursor-pointer">
            <input
              type="checkbox"
              checked={basicEnabled}
              onChange={(e) => setBasicEnabled(e.target.checked)}
            />
            <span>Aktifkan proteksi HTTP Basic Auth</span>
          </label>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium mb-1">Username</label>
            <input
              type="text"
              disabled={!basicEnabled}
              placeholder="staging_user"
              value={basicUser}
              onChange={(e) => setBasicUser(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono disabled:opacity-50"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-strong)",
                color: "var(--text-primary)",
              }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">
              Password {hasPassword ? "(kosongkan jika tidak diubah)" : "(min. 6 karakter)"}
            </label>
            <PasswordInput
              disabled={!basicEnabled}
              placeholder={hasPassword ? "••••••••" : "Password baru"}
              value={basicPassword}
              onChange={setBasicPassword}
              onCopied={() => onToast("success", "Password Basic Auth disalin.")}
            />
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div
          className="rounded-xl border p-5 space-y-3"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2">
            <Shield className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            <h3 className="text-sm font-semibold">Blocked IPs / CIDR</h3>
          </div>
          <textarea
            rows={6}
            placeholder={"203.0.113.5\n198.51.100.0/24"}
            value={ipsText}
            onChange={(e) => setIpsText(e.target.value)}
            className="w-full p-3 rounded-lg border font-mono text-xs"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          />
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>
            Satu alamat IPv4/IPv6 atau CIDR per baris. Divalidasi ketat anti-injeksi Nginx.
          </p>
        </div>

        <div
          className="rounded-xl border p-5 space-y-3"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2">
            <Shield className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            <h3 className="text-sm font-semibold">Blocked Bots (User-Agent)</h3>
          </div>
          <textarea
            rows={6}
            placeholder={"AhrefsBot\nSemrushBot\nMJ12bot"}
            value={botsText}
            onChange={(e) => setBotsText(e.target.value)}
            className="w-full p-3 rounded-lg border font-mono text-xs"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          />
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>
            Satu pola User-Agent per baris (hanya huruf, angka, titik, garis bawah, tanda hubung).
          </p>
        </div>
      </div>

      <div className="flex justify-end">
        <button
          type="submit"
          disabled={saving}
          className="h-11 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Save className="w-4 h-4" />
          {saving ? "Menyimpan..." : "Simpan Pengaturan Security"}
        </button>
      </div>
    </form>
  );
}

export function SiteSshFtpTab({
  siteId,
  domain,
  onToast,
}: {
  siteId: string;
  domain: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [items, setItems] = useState<SiteFtpUserItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [formOpen, setFormOpen] = useState(false);
  const [username, setUsername] = useState("");
  const [subpath, setSubpath] = useState("");
  const [password, setPassword] = useState("");
  const [ttlHours, setTtlHours] = useState<number>(24);
  const [busy, setBusy] = useState(false);
  const [delTarget, setDelTarget] = useState<SiteFtpUserItem | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.siteFtpList(siteId);
      setItems(res.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat akun SSH/FTP");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleCreate(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const res = await api.siteFtpCreate(siteId, {
        username: username.trim().toLowerCase(),
        home_subpath: subpath.trim(),
        password,
        ttl_hours: ttlHours,
      });
      onToast(
        "success",
        res.message || `Akun SFTP ${username} aktif untuk ${domain} (${ttlHours} jam).`,
      );
      setUsername("");
      setSubpath("");
      setPassword("");
      setTtlHours(24);
      setFormOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menambahkan akun SSH/FTP");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!delTarget) return;
    setBusy(true);
    try {
      await api.siteFtpDelete(siteId, delTarget.id);
      onToast("info", `Akun SSH/FTP ${delTarget.username} dihapus.`);
      setDelTarget(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus akun");
    } finally {
      setBusy(false);
    }
  }

  if (loading && items.length === 0) return <SkeletonCard rows={4} />;
  if (error && items.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Akun SSH/FTP terisolasi untuk direktori site <span className="font-mono">{domain}</span>.
        </p>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void load()}
            className="h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-sm cursor-pointer"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-4 h-4" /> Refresh
          </button>
          <button
            type="button"
            onClick={() => setFormOpen((v) => !v)}
            className="h-10 px-4 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Add SSH/FTP User
          </button>
        </div>
      </div>

      {formOpen && (
        <form
          onSubmit={(e) => void handleCreate(e)}
          className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          <div>
            <label className="block text-xs font-medium mb-1">Username (huruf kecil/angka/_/-)</label>
            <input
              type="text"
              required
              placeholder="deploy_ftp"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Subpath Home (opsional, relatif /public)</label>
            <input
              type="text"
              placeholder="uploads"
              value={subpath}
              onChange={(e) => setSubpath(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Masa Aktif (Auto-Expire)</label>
            <select
              value={ttlHours}
              onChange={(e) => setTtlHours(Number(e.target.value))}
              className="w-full h-11 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value={1}>1 Jam</option>
              <option value={6}>6 Jam</option>
              <option value={24}>24 Jam (Default)</option>
              <option value={168}>7 Hari</option>
              <option value={720}>30 Hari</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Password (min. 8 karakter)</label>
            <PasswordInput
              required
              minLength={8}
              value={password}
              onChange={setPassword}
              onCopied={() => onToast("success", "Password SSH/FTP disalin.")}
            />
          </div>
          <div className="md:col-span-2 lg:col-span-4 flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setFormOpen(false)}
              className="h-10 px-4 rounded-lg border text-sm cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
            >
              Batal
            </button>
            <button
              type="submit"
              disabled={busy}
              className="h-10 px-5 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <UserPlus className="w-4 h-4" /> Simpan User
            </button>
          </div>
        </form>
      )}

      {items.length === 0 ? (
        <EmptyState
          icon={<KeyRound className="w-6 h-6" />}
          title="Belum ada akun SSH/FTP tambahan"
          description="Tambahkan akun SSH/FTP terisolasi agar tim atau CI/CD dapat mengunggah file hanya ke direktori site ini."
        />
      ) : (
        <div
          className="rounded-xl border divide-y"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          {items.map((u) => {
            const isExpired =
              u.status === "expired" ||
              (u.expires_at != null && new Date(u.expires_at).getTime() <= Date.now());
            const expLabel = u.expires_at
              ? new Date(u.expires_at).toLocaleString("id-ID", {
                  dateStyle: "short",
                  timeStyle: "short",
                })
              : null;
            return (
              <div key={u.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-1 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-sm font-semibold">{u.username}</span>
                    <StatusBadge
                      label={isExpired ? "Kedaluwarsa — Generate Ulang" : "SFTP / Port 22"}
                      tone={isExpired ? "warn" : "ok"}
                    />
                    {expLabel && !isExpired && (
                      <StatusBadge label={`Aktif s/d ${expLabel}`} tone="neutral" />
                    )}
                  </div>
                  <p className="text-xs font-mono truncate" style={{ color: "var(--text-muted)" }}>
                    home: /public/{u.home_subpath} · sftp {u.username}@&lt;server-ip&gt; (Port 22)
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setDelTarget(u)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer shrink-0"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                >
                  <Trash2 className="w-3.5 h-3.5" /> Hapus
                </button>
              </div>
            );
          })}
        </div>
      )}

      <ConfirmModal
        open={delTarget != null}
        title={`Hapus akun ${delTarget?.username ?? ""}?`}
        description="Akun SSH/FTP dan kredensial terenkripsinya akan dicabut secara permanen."
        confirmLabel="Hapus Akun"
        busy={busy}
        onCancel={() => setDelTarget(null)}
        onConfirm={confirmDelete}
      />
    </div>
  );
}
