import { Lock, Save, ShieldCheck, Terminal } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type WafConfig } from "../api";
import { ConfirmModal, StatusBadge, type ToastKind } from "./UiPrimitives";

const RESERVED_SSH_PORTS = new Set([80, 443, 3306, 5432, 8080, 51820]);

const LOGIN_BAN_DURATIONS = [
  { value: 15, label: "15 Menit" },
  { value: 60, label: "1 Jam" },
  { value: 1440, label: "24 Jam" },
  { value: 0, label: "Permanen" },
];

const SSH_BAN_DURATIONS = [
  { value: 60, label: "1 Jam" },
  { value: 1440, label: "24 Jam" },
  { value: 10080, label: "7 Hari" },
  { value: 0, label: "Permanen" },
];

export function SshPortCard({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [currentPort, setCurrentPort] = useState<number>(22);
  const [portInput, setPortInput] = useState<string>("22");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [confirmOpen, setConfirmOpen] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await api.securityWafGet();
      const p = res.config.ssh_port || 22;
      setCurrentPort(p);
      setPortInput(String(p));
    } catch {
      // fallback default 22
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const parsedPort = Number.parseInt(portInput, 10);
  const portValid =
    Number.isInteger(parsedPort) &&
    !RESERVED_SSH_PORTS.has(parsedPort) &&
    (parsedPort === 22 || (parsedPort >= 1024 && parsedPort <= 65535));

  async function applySshPort() {
    if (!portValid) return;
    setConfirmOpen(false);
    setBusy(true);
    try {
      const res = await api.securityUpdateSshPort(parsedPort);
      setCurrentPort(res.ssh_port);
      setPortInput(String(res.ssh_port));
      onToast("success", res.message || `Port SSH berhasil diubah ke ${res.ssh_port}.`);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengubah port SSH");
    } finally {
      setBusy(false);
    }
  }

  function handleRequestChange() {
    if (!portValid) {
      onToast(
        "error",
        "Port SSH harus 22 atau 1024–65535 (selain port sistem 80, 443, 3306, 5432, 8080, 51820).",
      );
      return;
    }
    if (parsedPort === currentPort) {
      onToast("info", `Port SSH saat ini sudah aktif di port ${currentPort}.`);
      return;
    }
    setConfirmOpen(true);
  }

  return (
    <div
      className="rounded-xl border p-5 space-y-4"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Terminal className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
          <div>
            <h2 className="text-base font-semibold">Custom Port SSH (Anti-Lockout Ubuntu ssh.socket)</h2>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Membuka UFW port baru dulu, validasi <code className="font-mono">sshd -t</code> &amp; listener aktif sebelum menutup port lama.
            </p>
          </div>
        </div>
        <StatusBadge label={loading ? "Memuat..." : `Port Aktif: ${currentPort}/tcp`} tone="ok" />
      </div>

      <div className="flex flex-wrap items-end gap-3">
        <div className="w-48">
          <label className="block text-xs font-medium mb-1">Port SSH Baru (22 / 1024–65535)</label>
          <input
            type="number"
            min={22}
            max={65535}
            disabled={busy || loading}
            value={portInput}
            onChange={(e) => setPortInput(e.target.value)}
            className="w-full h-11 px-3 rounded-lg border font-mono text-sm"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <button
          type="button"
          disabled={busy || loading || !portValid || parsedPort === currentPort}
          onClick={handleRequestChange}
          className="min-h-11 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50 transition active:scale-[0.98]"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Save className="w-4 h-4" />
          {busy ? "Menerapkan Port..." : "Simpan Port SSH"}
        </button>
        <div className="text-xs font-mono px-3 py-2.5 rounded-lg border" style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
          ssh -p {portValid ? parsedPort : currentPort} user@server-ip
        </div>
      </div>

      <ConfirmModal
        open={confirmOpen}
        title={`Ubah Port SSH ke ${parsedPort}/tcp?`}
        description={`Agent akan membuka UFW limit ${parsedPort}/tcp, memperbarui sshd & ssh.socket, lalu memverifikasi listener aktif sebelum menutup port ${currentPort}/tcp. Setelah berhasil, gunakan perintah: ssh -p ${parsedPort} user@<IP-Server>.`}
        confirmLabel={`Terapkan Port ${parsedPort}`}
        cancelLabel="Batal"
        busy={busy}
        onConfirm={() => void applySshPort()}
        onCancel={() => setConfirmOpen(false)}
      />
    </div>
  );
}

function ToggleSwitch({
  checked,
  disabled,
  label,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition cursor-pointer disabled:opacity-50 focus-visible:ring-2"
      style={{
        background: checked ? "var(--status-safe)" : "var(--bg-canvas)",
        borderColor: checked ? "var(--status-safe)" : "var(--border-strong)",
      }}
    >
      <span
        className="inline-block h-4 w-4 rounded-full transition-transform"
        style={{
          background: "var(--bg-surface)",
          transform: checked ? "translateX(22px)" : "translateX(3px)",
        }}
      />
    </button>
  );
}

export function AutoBanSettingsCard({
  cfg,
  busy,
  onChange,
  onSave,
}: {
  cfg: WafConfig;
  busy: boolean;
  onChange: (next: WafConfig) => void;
  onSave: () => Promise<void>;
}) {
  return (
    <div
      className="rounded-xl border p-5 space-y-4"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Lock className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          <div>
            <h3 className="text-base font-semibold">Auto-Blokir IP Otomatis (Login Form Panel &amp; SSH)</h3>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Blokir otomatis IP penyerang ke Nginx WAF &amp; UFW beserta auto-unban saat masa berlaku habis.
            </p>
          </div>
        </div>
        <span
          className="px-2.5 py-1 rounded-full text-xs font-medium inline-flex items-center gap-1.5 border"
          style={{
            background: "var(--status-safe-bg)",
            borderColor: "var(--status-safe-border)",
            color: "var(--status-safe)",
          }}
        >
          <ShieldCheck className="w-3.5 h-3.5" /> Anti-Ban Localhost &amp; Cloudflare Aktif
        </span>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* 1. Auto-Ban Login Form Panel */}
        <div
          className="rounded-lg border p-4 space-y-3"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-start justify-between gap-3">
            <div>
              <p className="text-sm font-semibold">Auto-Blok IP Login Form Panel</p>
              <p className="text-xs mt-0.5" style={{ color: "var(--text-secondary)" }}>
                Otomatis memblokir IP yang gagal login panel berulang dalam window 10 menit.
              </p>
            </div>
            <ToggleSwitch
              checked={cfg.auto_ban_login}
              disabled={busy}
              label="Toggle Auto-Blok IP Login Form Panel"
              onChange={(v) => onChange({ ...cfg, auto_ban_login: v })}
            />
          </div>

          <div className="grid grid-cols-2 gap-3 pt-1">
            <div>
              <label className="block text-xs font-medium mb-1">Batas Gagal (3–50x)</label>
              <input
                type="number"
                min={3}
                max={50}
                disabled={busy || !cfg.auto_ban_login}
                value={cfg.login_fail_threshold}
                onChange={(e) =>
                  onChange({
                    ...cfg,
                    login_fail_threshold: Math.max(3, Math.min(50, Number(e.target.value) || 5)),
                  })
                }
                className="w-full h-10 px-3 rounded-lg border font-mono text-sm disabled:opacity-50"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Durasi Blokir</label>
              <select
                disabled={busy || !cfg.auto_ban_login}
                value={cfg.login_ban_mins}
                onChange={(e) => onChange({ ...cfg, login_ban_mins: Number(e.target.value) })}
                className="w-full h-10 px-3 rounded-lg border text-sm disabled:opacity-50"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                {LOGIN_BAN_DURATIONS.map((d) => (
                  <option key={d.value} value={d.value}>
                    {d.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </div>

        {/* 2. Auto-Ban SSH Brute-Force */}
        <div
          className="rounded-lg border p-4 space-y-3"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-start justify-between gap-3">
            <div>
              <p className="text-sm font-semibold">Auto-Blok IP Brute-Force SSH</p>
              <p className="text-xs mt-0.5" style={{ color: "var(--text-secondary)" }}>
                Worker memantau log SSH tiap 2 menit &amp; memblokir IP penyerang ke UFW/Nginx.
              </p>
            </div>
            <ToggleSwitch
              checked={cfg.auto_ban_ssh}
              disabled={busy}
              label="Toggle Auto-Blok IP Brute-Force SSH"
              onChange={(v) => onChange({ ...cfg, auto_ban_ssh: v })}
            />
          </div>

          <div className="grid grid-cols-2 gap-3 pt-1">
            <div>
              <label className="block text-xs font-medium mb-1">Batas Gagal (3–100x)</label>
              <input
                type="number"
                min={3}
                max={100}
                disabled={busy || !cfg.auto_ban_ssh}
                value={cfg.ssh_fail_threshold}
                onChange={(e) =>
                  onChange({
                    ...cfg,
                    ssh_fail_threshold: Math.max(3, Math.min(100, Number(e.target.value) || 10)),
                  })
                }
                className="w-full h-10 px-3 rounded-lg border font-mono text-sm disabled:opacity-50"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Durasi Blokir</label>
              <select
                disabled={busy || !cfg.auto_ban_ssh}
                value={cfg.ssh_ban_mins}
                onChange={(e) => onChange({ ...cfg, ssh_ban_mins: Number(e.target.value) })}
                className="w-full h-10 px-3 rounded-lg border text-sm disabled:opacity-50"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                {SSH_BAN_DURATIONS.map((d) => (
                  <option key={d.value} value={d.value}>
                    {d.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </div>
      </div>

      <div className="flex justify-end">
        <button
          type="button"
          disabled={busy}
          onClick={() => void onSave()}
          className="min-h-10 px-5 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50 transition active:scale-[0.98]"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Save className="w-4 h-4" />
          {busy ? "Menyimpan..." : "Simpan Pengaturan Auto-Blokir"}
        </button>
      </div>
    </div>
  );
}
