import { Cloud, KeyRound, Lock, Plus, RefreshCw, RotateCcw, Shield, ShieldAlert, Sparkles, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type FirewallRuleItem, type SshKeyItem } from "../api";
import { SshPortCard } from "../components/SecurityAutoBanCard";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";
import { AiSecurityAuditTab } from "./AiSecurityAuditTab";
import { CloudflareEdgeTab, VpnTab, WafIpsTab } from "./SecuritySuiteTabs";

export function FirewallSshPage({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [activeTab, setActiveTab] = useState<"firewall" | "ssh" | "waf" | "vpn" | "cloudflare" | "ai_audit">("firewall");
  const [rules, setRules] = useState<FirewallRuleItem[]>([]);
  const [keys, setKeys] = useState<SshKeyItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [action, setAction] = useState<"allow" | "deny">("allow");
  const [protocol, setProtocol] = useState<"tcp" | "udp">("tcp");
  const [port, setPort] = useState("3306");
  const [cidr, setCidr] = useState("0.0.0.0/0");
  const [comment, setComment] = useState("");

  const [sshLabel, setSshLabel] = useState("");
  const [sshKey, setSshKey] = useState("");
  const [sshTtlHours, setSshTtlHours] = useState<number>(0);
  const [resetOpen, setResetOpen] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [fw, sk] = await Promise.all([api.firewallList(), api.sshKeysList()]);
      setRules(fw.items);
      setKeys(sk.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat firewall & SSH");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleAddRule(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.createFirewall({
        action,
        protocol,
        port: Number(port),
        source_cidr: cidr.trim(),
        comment: comment.trim(),
      });
      setComment("");
      onToast("success", "Aturan firewall ditambahkan & disinkronkan.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Ditolak oleh Anti-Lockout Safeguard");
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteRule(id: string) {
    try {
      await api.deleteFirewall(id);
      onToast("info", "Aturan firewall dihapus.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Rule protected tidak dapat dihapus");
    }
  }

  async function confirmResetSafe() {
    setBusy(true);
    try {
      await api.resetSafeFirewall();
      onToast("success", "Firewall di-reset ke aturan aman (port 22, 80, 443, 8080).");
      setResetOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal reset firewall");
    } finally {
      setBusy(false);
    }
  }

  async function handleAddSshKey(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.createSshKey(sshLabel.trim(), sshKey.trim(), sshTtlHours > 0 ? sshTtlHours : null);
      setSshLabel("");
      setSshKey("");
      setSshTtlHours(0);
      onToast("success", "SSH public key ditambahkan (authorized_keys 0600).");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Format SSH public key tidak valid");
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteSshKey(id: string) {
    try {
      await api.deleteSshKey(id);
      onToast("info", "SSH key dihapus.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus SSH key");
    }
  }

  if (loading && rules.length === 0) return <SkeletonCard rows={5} />;
  if (error && rules.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-5">
      {/* Tab Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "firewall"}
            onClick={() => setActiveTab("firewall")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "firewall"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <Shield className="w-4 h-4" />
            Host Firewall ({rules.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "ssh"}
            onClick={() => setActiveTab("ssh")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "ssh"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <KeyRound className="w-4 h-4" />
            SSH Public Keys ({keys.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "waf"}
            onClick={() => setActiveTab("waf")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "waf"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <ShieldAlert className="w-4 h-4" />
            WAF &amp; IPS
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "vpn"}
            onClick={() => setActiveTab("vpn")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "vpn"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <Lock className="w-4 h-4" />
            VPN (WireGuard)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "cloudflare"}
            onClick={() => setActiveTab("cloudflare")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "cloudflare"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <Cloud className="w-4 h-4" />
            Cloudflare Edge
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "ai_audit"}
            onClick={() => setActiveTab("ai_audit")}
            className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer active:scale-[0.98]"
            style={
              activeTab === "ai_audit"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-surface)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <Sparkles className="w-4 h-4" />
            AI Security Audit
          </button>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={load}
            className="min-h-10 px-3 rounded-lg border inline-flex items-center gap-2 text-sm cursor-pointer"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          {activeTab === "firewall" && (
            <button
              type="button"
              onClick={() => setResetOpen(true)}
              className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--accent-primary)" }}
            >
              <RotateCcw className="w-4 h-4" />
              Safe Reset
            </button>
          )}
        </div>
      </div>

      {/* Tab 1: Host Firewall */}
      {activeTab === "firewall" && (
      <div className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Shield className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-base font-semibold">Host Firewall (UFW + Anti-Lockout Safeguard)</h2>
          </div>
          <span className="text-xs" style={{ color: "var(--text-muted)" }}>
            Port 22, 80, 443 selalu diproteksi otomatis agar akses server tidak terkunci.
          </span>
        </div>

        <form
          onSubmit={handleAddRule}
          className="rounded-xl border p-4 grid grid-cols-1 md:grid-cols-6 gap-3 items-end"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div>
            <label className="block text-xs font-medium mb-1">Aksi</label>
            <select
              value={action}
              onChange={(e) => setAction(e.target.value as "allow" | "deny")}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="allow">ALLOW</option>
              <option value="deny">DENY</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Protokol</label>
            <select
              value={protocol}
              onChange={(e) => setProtocol(e.target.value as "tcp" | "udp")}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="tcp">TCP</option>
              <option value="udp">UDP</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Port</label>
            <input
              type="number"
              min={1}
              max={65535}
              required
              value={port}
              onChange={(e) => setPort(e.target.value)}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Source CIDR</label>
            <input
              type="text"
              required
              value={cidr}
              onChange={(e) => setCidr(e.target.value)}
              className="w-full h-12 px-3 rounded-lg border font-mono text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Catatan</label>
            <input
              type="text"
              placeholder="Opsional"
              value={comment}
              onChange={(e) => setComment(e.target.value)}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            className="min-h-12 px-4 rounded-lg inline-flex items-center justify-center gap-1.5 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Tambah
          </button>
        </form>

        <div
          className="rounded-xl border overflow-x-auto"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                <th className="px-4 py-3 font-medium">Aksi</th>
                <th className="px-4 py-3 font-medium">Port</th>
                <th className="px-4 py-3 font-medium">Source</th>
                <th className="px-4 py-3 font-medium">Keterangan</th>
                <th className="px-4 py-3 font-medium text-right">Hapus</th>
              </tr>
            </thead>
            <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
              {rules.map((r) => (
                <tr key={r.id}>
                  <td className="px-4 py-3">
                    <StatusBadge label={r.action.toUpperCase()} tone={r.action === "allow" ? "ok" : "warn"} />
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">
                    {r.port}/{r.protocol}
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">{r.source_cidr}</td>
                  <td className="px-4 py-3 text-xs">
                    <span className="mr-2">{r.comment || "-"}</span>
                    {r.is_protected && <StatusBadge label="Protected" tone="ok" />}
                  </td>
                  <td className="px-4 py-3 text-right">
                    {!r.is_protected && (
                      <button
                        type="button"
                        onClick={() => void handleDeleteRule(r.id)}
                        className="p-2 rounded cursor-pointer"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      )}

      {/* Tab 2: SSH Public Keys */}
      {activeTab === "ssh" && (
      <div className="space-y-4">
        <SshPortCard onToast={onToast} />

        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <KeyRound className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-base font-semibold">SSH Public Keys (Sinkronisasi authorized_keys 0600)</h2>
          </div>
          <span className="text-xs" style={{ color: "var(--text-muted)" }}>
            Key bawaan admin tetap aman &amp; tidak pernah tertimpa.
          </span>
        </div>

        <form
          onSubmit={handleAddSshKey}
          className="rounded-xl border p-4 grid grid-cols-1 md:grid-cols-5 gap-3 items-end"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div>
            <label className="block text-xs font-medium mb-1">Label</label>
            <input
              type="text"
              required
              placeholder="laptop-admin"
              value={sshLabel}
              onChange={(e) => setSshLabel(e.target.value)}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div className="md:col-span-2">
            <label className="block text-xs font-medium mb-1">Public Key (ssh-ed25519 / ssh-rsa)</label>
            <input
              type="text"
              required
              placeholder="ssh-ed25519 AAAAC3..."
              value={sshKey}
              onChange={(e) => setSshKey(e.target.value)}
              className="w-full h-12 px-3 rounded-lg border font-mono text-xs"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Masa Aktif</label>
            <select
              value={sshTtlHours}
              onChange={(e) => setSshTtlHours(Number(e.target.value))}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value={0}>Permanen</option>
              <option value={1}>1 Jam</option>
              <option value={24}>24 Jam (1 Hari)</option>
              <option value={168}>7 Hari</option>
              <option value={720}>30 Hari</option>
              <option value={2160}>90 Hari</option>
            </select>
          </div>
          <button
            type="submit"
            disabled={busy}
            className="min-h-12 px-4 rounded-lg inline-flex items-center justify-center gap-1.5 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Tambah Key
          </button>
        </form>

        {keys.length === 0 ? (
          <EmptyState
            icon={<KeyRound className="w-6 h-6" />}
            title="Belum ada SSH Key"
            description="Tambahkan kunci publik SSH untuk akses admin tanpa password."
          />
        ) : (
          <div
            className="rounded-xl border divide-y"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            {keys.map((k) => {
              const expDate = k.expires_at ? new Date(k.expires_at) : null;
              const isExpiringSoon = expDate ? expDate.getTime() - Date.now() < 24 * 3600 * 1000 : false;
              return (
                <div key={k.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-sm">
                  <div className="space-y-0.5 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <p className="font-medium">{k.label}</p>
                      {expDate ? (
                        <StatusBadge
                          label={`Kedaluwarsa: ${expDate.toLocaleString("id-ID", { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" })}`}
                          tone={isExpiringSoon ? "warn" : "ok"}
                        />
                      ) : (
                        <StatusBadge label="Permanen" tone="neutral" />
                      )}
                    </div>
                    <p className="font-mono text-xs truncate" style={{ color: "var(--text-muted)" }}>
                      {k.fingerprint}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleDeleteSshKey(k.id)}
                    className="p-2 rounded cursor-pointer"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
      )}

      {activeTab === "waf" && <WafIpsTab onToast={onToast} />}

      {activeTab === "vpn" && <VpnTab onToast={onToast} />}

      {activeTab === "cloudflare" && <CloudflareEdgeTab onToast={onToast} />}

      {activeTab === "ai_audit" && <AiSecurityAuditTab onToast={onToast} />}

      <ConfirmModal
        open={resetOpen}
        title="Reset Firewall ke Safe Baseline?"
        description="Semua aturan kustom akan dihapus, menyisakan port terproteksi (22, 80, 443, 8080)."
        confirmLabel="Safe Reset"
        busy={busy}
        onCancel={() => setResetOpen(false)}
        onConfirm={confirmResetSafe}
      />
    </div>
  );
}
