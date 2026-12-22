import {
  Ban,
  Cloud,
  Copy,
  Download,
  Flame,
  Lock,
  Plus,
  Power,
  RefreshCw,
  Save,
  ShieldAlert,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import {
  api,
  type BannedIpItem,
  type CloudflareConfigStatus,
  type VpnPeerItem,
  type VpnStatus,
  type WafConfig,
} from "../api";
import { AutoBanSettingsCard } from "../components/SecurityAutoBanCard";
import {
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export function WafIpsTab({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [cfg, setCfg] = useState<WafConfig | null>(null);
  const [banned, setBanned] = useState<BannedIpItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [ipInput, setIpInput] = useState("");
  const [reasonInput, setReasonInput] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.securityWafGet();
      setCfg(res.config);
      setBanned(res.banned_ips);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat WAF & IPS");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function saveWafConfig() {
    if (!cfg) return;
    setBusy(true);
    try {
      const res = await api.securityWafUpdate({
        enabled: cfg.enabled,
        block_sqli: cfg.block_sqli,
        block_xss: cfg.block_xss,
        block_lfi: cfg.block_lfi,
        block_scanners: cfg.block_scanners,
        rate_limit_login: cfg.rate_limit_login,
        rate_limit_rpm: cfg.rate_limit_rpm,
        auto_ban_login: cfg.auto_ban_login,
        login_fail_threshold: cfg.login_fail_threshold,
        login_ban_mins: cfg.login_ban_mins,
        auto_ban_ssh: cfg.auto_ban_ssh,
        ssh_fail_threshold: cfg.ssh_fail_threshold,
        ssh_ban_mins: cfg.ssh_ban_mins,
      });
      onToast("success", res.message || "Aturan WAF & Auto-Blokir tersinkron.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan WAF & Auto-Blokir");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveWaf(e: FormEvent) {
    e.preventDefault();
    await saveWafConfig();
  }

  async function handleBanIp(e: FormEvent) {
    e.preventDefault();
    if (!ipInput.trim()) return;
    setBusy(true);
    try {
      await api.securityIpsBan(ipInput.trim(), reasonInput.trim());
      setIpInput("");
      setReasonInput("");
      onToast("success", "IP berhasil diblokir di Nginx & UFW.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memblokir IP");
    } finally {
      setBusy(false);
    }
  }

  async function handleUnban(id: string) {
    setBusy(true);
    try {
      await api.securityIpsUnban(id);
      onToast("info", "IP dicabut dari daftar blokir.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal unban IP");
    } finally {
      setBusy(false);
    }
  }

  if (loading && !cfg) return <SkeletonCard rows={5} />;
  if (error && !cfg) return <ErrorState message={error} onRetry={load} />;
  if (!cfg) return null;

  const toggles: Array<{ key: keyof WafConfig; label: string; desc: string }> = [
    { key: "enabled", label: "Aktifkan Native Nginx WAF", desc: "Master switch proteksi WAF untuk seluruh site (CF-Connecting-IP aware)." },
    { key: "block_sqli", label: "Blokir SQL Injection (SQLi)", desc: "Tolak pola UNION SELECT, information_schema, sleep(), benchmark(), outfile." },
    { key: "block_xss", label: "Blokir Cross-Site Scripting (XSS)", desc: "Tolak payload <script, javascript:, onerror=, onload= di URI." },
    { key: "block_lfi", label: "Blokir LFI & Path Traversal", desc: "Tolak ../, /etc/passwd, /etc/shadow, wp-config.php.bak." },
    { key: "block_scanners", label: "Blokir Exploit Scanners", desc: "Tolak sqlmap, nikto, wpscan, acunetix, masscan, nmap, nuclei." },
    { key: "rate_limit_login", label: "Rate Limit Login Zone", desc: "Aktifkan zona limit_req_zone anti brute-force per IP." },
  ];

  return (
    <div className="space-y-5">
      <form
        onSubmit={(e) => void handleSaveWaf(e)}
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-base font-semibold inline-flex items-center gap-2">
            <ShieldAlert className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            Native Nginx WAF (0 MB RAM Ekstra · Fail-Safe Rollback)
          </h3>
          <StatusBadge label={cfg.enabled ? "WAF AKTIF" : "NONAKTIF"} tone={cfg.enabled ? "ok" : "warn"} />
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {toggles.map((t) => (
            <label
              key={t.key}
              className="flex items-start gap-3 p-3 rounded-lg border cursor-pointer"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              <input
                type="checkbox"
                className="mt-1"
                checked={Boolean(cfg[t.key])}
                onChange={(e) => setCfg({ ...cfg, [t.key]: e.target.checked })}
              />
              <div>
                <div className="text-sm font-medium">{t.label}</div>
                <div className="text-xs" style={{ color: "var(--text-muted)" }}>{t.desc}</div>
              </div>
            </label>
          ))}
        </div>

        <div className="flex flex-wrap items-end justify-between gap-3 pt-1">
          <div className="w-56">
            <label className="block text-xs font-medium mb-1">Batas Rate Limit (req/menit)</label>
            <input
              type="number"
              min={5}
              max={600}
              value={cfg.rate_limit_rpm}
              onChange={(e) => setCfg({ ...cfg, rate_limit_rpm: Number(e.target.value) || 15 })}
              className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            className="h-10 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Save className="w-4 h-4" />
            {busy ? "Menyinkronkan..." : "Simpan & Terapkan ke Nginx"}
          </button>
        </div>
      </form>

      <AutoBanSettingsCard cfg={cfg} busy={busy} onChange={setCfg} onSave={saveWafConfig} />

      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-base font-semibold inline-flex items-center gap-2">
            <Ban className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            IPS Global IP Blocklist ({banned.length})
          </h3>
          <button
            type="button"
            onClick={() => void load()}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Refresh
          </button>
        </div>

        <form onSubmit={(e) => void handleBanIp(e)} className="grid grid-cols-1 md:grid-cols-3 gap-3 items-end">
          <div>
            <label className="block text-xs font-medium mb-1">IP / CIDR Penyerang</label>
            <input
              type="text"
              required
              placeholder="203.0.113.42"
              value={ipInput}
              onChange={(e) => setIpInput(e.target.value)}
              className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Alasan Blokir</label>
            <input
              type="text"
              placeholder="Brute-force wp-login / scanner"
              value={reasonInput}
              onChange={(e) => setReasonInput(e.target.value)}
              className="w-full h-10 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            className="h-10 px-4 rounded-lg inline-flex items-center justify-center gap-1.5 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Ban IP Sekarang
          </button>
        </form>

        {banned.length === 0 ? (
          <EmptyState
            icon={<Ban className="w-6 h-6" />}
            title="Belum ada IP terblokir"
            description="IP yang diblokir akan langsung ditolak (HTTP 403) di Nginx dan di-drop oleh UFW."
          />
        ) : (
          <div className="rounded-lg border divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {banned.map((b) => (
              <div key={b.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-sm font-semibold">{b.ip_cidr}</span>
                    <StatusBadge label={b.source} tone="warn" />
                  </div>
                  <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                    {b.reason || "Manual IPS block"}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleUnban(b.id)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                >
                  <Trash2 className="w-3.5 h-3.5" /> Unban
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

export function VpnTab({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [status, setStatus] = useState<VpnStatus | null>(null);
  const [peers, setPeers] = useState<VpnPeerItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [peerName, setPeerName] = useState("");
  const [endpointHost, setEndpointHost] = useState(window.location.hostname || "139.190.105.108");
  const [generatedConf, setGeneratedConf] = useState<{ name: string; config: string } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.securityVpnGet();
      setStatus(res.status);
      setPeers(res.peers);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat status VPN");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleToggle(enable: boolean) {
    setBusy(true);
    try {
      const res = await api.securityVpnToggle(enable);
      onToast("success", res.detail || (enable ? "WireGuard VPN diaktifkan." : "WireGuard VPN dimatikan."));
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengubah status VPN");
    } finally {
      setBusy(false);
    }
  }

  async function handleAddPeer(e: FormEvent) {
    e.preventDefault();
    if (!peerName.trim()) return;
    setBusy(true);
    try {
      const res = await api.securityVpnCreatePeer(peerName.trim(), endpointHost.trim());
      setPeerName("");
      setGeneratedConf({ name: res.name, config: res.client_config });
      onToast("success", `Peer VPN ${res.name} (${res.allowed_ip}) dibuat.`);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat peer VPN");
    } finally {
      setBusy(false);
    }
  }

  async function handleDeletePeer(id: string) {
    setBusy(true);
    try {
      await api.securityVpnDeletePeer(id);
      onToast("info", "Peer VPN dicabut.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus peer");
    } finally {
      setBusy(false);
    }
  }

  function downloadConf(name: string, content: string) {
    const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${name}-wg0.conf`;
    a.click();
    URL.revokeObjectURL(url);
  }

  if (loading && !status) return <SkeletonCard rows={4} />;
  if (error && !status) return <ErrorState message={error} onRetry={load} />;
  if (!status) return null;

  return (
    <div className="space-y-5">
      <div
        className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Lock className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            <h3 className="text-base font-semibold">WireGuard VPN Server ({status.interface_name})</h3>
            <StatusBadge
              label={status.active ? "AKTIF" : status.installed ? "NONAKTIF" : "BELUM TERPASANG"}
              tone={status.active ? "ok" : "warn"}
            />
          </div>
          <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
            Port: UDP/{status.listen_port} · Subnet: {status.subnet} · {status.detail}
          </p>
          {status.server_public_key && (
            <p className="text-xs font-mono break-all" style={{ color: "var(--text-secondary)" }}>
              Server Public Key: {status.server_public_key}
            </p>
          )}
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void load()}
            className="h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-sm cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-4 h-4" /> Refresh
          </button>
          <button
            type="button"
            disabled={busy || !status.installed}
            onClick={() => void handleToggle(!status.active)}
            className="h-10 px-4 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-40"
            style={{
              background: status.active ? "var(--bg-canvas)" : "var(--accent-primary)",
              border: status.active ? "1px solid var(--border-strong)" : "none",
              color: status.active ? "var(--text-primary)" : "var(--bg-surface)",
            }}
          >
            <Power className="w-4 h-4" />
            {status.active ? "Matikan VPN" : "Aktifkan VPN Server"}
          </button>
        </div>
      </div>

      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <h3 className="text-base font-semibold">Client Peers ({peers.length})</h3>
        <form onSubmit={(e) => void handleAddPeer(e)} className="grid grid-cols-1 md:grid-cols-3 gap-3 items-end">
          <div>
            <label className="block text-xs font-medium mb-1">Nama Perangkat / Peer</label>
            <input
              type="text"
              required
              placeholder="laptop-admin"
              value={peerName}
              onChange={(e) => setPeerName(e.target.value)}
              className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Endpoint Server (IP / Domain)</label>
            <input
              type="text"
              required
              value={endpointHost}
              onChange={(e) => setEndpointHost(e.target.value)}
              className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <button
            type="submit"
            disabled={busy || !status.installed}
            className="h-10 px-4 rounded-lg inline-flex items-center justify-center gap-1.5 text-sm font-medium cursor-pointer disabled:opacity-40"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Buat Client Peer
          </button>
        </form>

        {peers.length === 0 ? (
          <EmptyState
            icon={<Lock className="w-6 h-6" />}
            title="Belum ada client VPN"
            description="Buat peer baru untuk mendapatkan file konfigurasi .conf siap impor ke aplikasi WireGuard."
          />
        ) : (
          <div className="rounded-lg border divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {peers.map((p) => (
              <div key={p.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-sm font-semibold">{p.name}</span>
                    <StatusBadge label={p.allowed_ip} tone="ok" />
                  </div>
                  <p className="text-xs font-mono truncate max-w-md" style={{ color: "var(--text-muted)" }}>
                    pub: {p.public_key}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleDeletePeer(p.id)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                >
                  <Trash2 className="w-3.5 h-3.5" /> Cabut
                </button>
              </div>
            ))}
          </div>
        )}
      </div>

      {generatedConf && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(0, 0, 0, 0.55)" }}
        >
          <div
            className="w-full max-w-lg rounded-xl border p-5 space-y-4 shadow-xl"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold">Konfigurasi WireGuard — {generatedConf.name}</h3>
              <button type="button" onClick={() => setGeneratedConf(null)} className="p-1 cursor-pointer">
                <X className="w-4 h-4" />
              </button>
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Private key hanya ditampilkan satu kali ini. Simpan atau unduh file <code>.conf</code> sekarang.
            </p>
            <pre
              className="p-3 rounded-lg border text-xs font-mono overflow-x-auto"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              {generatedConf.config}
            </pre>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard.writeText(generatedConf.config);
                  onToast("success", "Konfigurasi WireGuard disalin.");
                }}
                className="h-10 px-4 rounded-lg border inline-flex items-center gap-1.5 text-sm cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <Copy className="w-4 h-4" /> Copy
              </button>
              <button
                type="button"
                onClick={() => downloadConf(generatedConf.name, generatedConf.config)}
                className="h-10 px-4 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Download className="w-4 h-4" /> Unduh .conf
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export function CloudflareEdgeTab({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [cfg, setCfg] = useState<CloudflareConfigStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [zoneId, setZoneId] = useState("");
  const [zoneName, setZoneName] = useState("");
  const [accountId, setAccountId] = useState("");
  const [apiToken, setApiToken] = useState("");
  const [syncIps, setSyncIps] = useState(true);
  const [autoProxied, setAutoProxied] = useState(true);
  const [securityLevel, setSecurityLevel] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<string>("");

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.cloudflareConfigGet();
      setCfg(res);
      setZoneName(res.zone_name || "");
      setSyncIps(res.sync_ips_to_edge);
      setAutoProxied(res.auto_dns_proxied);
      setSecurityLevel(res.security_level ?? null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat konfigurasi Cloudflare");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleSave(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.cloudflareConfigSave({
        zone_id: zoneId.trim() || undefined,
        zone_name: zoneName.trim() || undefined,
        account_id: accountId.trim() || undefined,
        api_token: apiToken.trim() || undefined,
        sync_ips_to_edge: syncIps,
        auto_dns_proxied: autoProxied,
      });
      setApiToken("");
      setZoneId("");
      setAccountId("");
      onToast("success", "Kredensial Cloudflare disimpan terenkripsi (AES-256-GCM).");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan konfigurasi Cloudflare");
    } finally {
      setBusy(false);
    }
  }

  async function handleTest() {
    setBusy(true);
    setTestResult("");
    try {
      const res = await api.cloudflareTest();
      const msg = `Terhubung ke Zone ${res.zone_name} (${res.status} · ${res.plan})`;
      setTestResult(msg);
      onToast("success", msg);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Tes koneksi Cloudflare gagal");
    } finally {
      setBusy(false);
    }
  }

  async function handleSecurityLevel(level: "under_attack" | "high" | "medium") {
    setBusy(true);
    try {
      const res = await api.cloudflareSecurityLevel(level);
      setSecurityLevel(res.level || level);
      onToast("success", res.message);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengubah Security Level");
    } finally {
      setBusy(false);
    }
  }

  async function handlePurgeCache() {
    setBusy(true);
    try {
      const res = await api.cloudflarePurgeCache();
      onToast("success", res.message);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal Purge Cache");
    } finally {
      setBusy(false);
    }
  }

  if (loading && !cfg) return <SkeletonCard rows={4} />;
  if (error && !cfg) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-5">
      <div
        className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Cloud className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
            <h3 className="text-base font-semibold">Cloudflare Edge WAF, Cache &amp; DNS</h3>
            <StatusBadge
              label={cfg?.configured ? "TERHUBUNG" : "BELUM DIKONFIGURASI"}
              tone={cfg?.configured ? "ok" : "warn"}
            />
            {securityLevel && (
              <StatusBadge
                label={
                  securityLevel === "under_attack"
                    ? "MODE: UNDER ATTACK"
                    : `MODE: NORMAL (${securityLevel.toUpperCase()})`
                }
                tone={securityLevel === "under_attack" ? "warn" : "ok"}
              />
            )}
          </div>
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>
            API Token dienkripsi AES-256-GCM di server (tidak pernah dikembalikan ke browser). Zone ID tersimpan:{" "}
            <span className="font-mono">{cfg?.zone_id_masked || "—"}</span>
          </p>
          {testResult && (
            <p className="text-xs font-medium" style={{ color: "var(--accent-primary)" }}>
              ✓ {testResult}
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy || !cfg?.configured}
            onClick={() => void handleTest()}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-40"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Test Koneksi
          </button>
          <button
            type="button"
            disabled={busy || !cfg?.configured}
            onClick={() => void handlePurgeCache()}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-40"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <Sparkles className="w-3.5 h-3.5" /> Purge Cache
          </button>
          <button
            type="button"
            disabled={busy || !cfg?.configured}
            aria-pressed={securityLevel === "under_attack"}
            onClick={() => void handleSecurityLevel("under_attack")}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-40 transition"
            style={
              securityLevel === "under_attack"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "transparent",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-secondary)",
                  }
            }
          >
            <Flame className="w-3.5 h-3.5" /> Under Attack Mode
          </button>
          <button
            type="button"
            disabled={busy || !cfg?.configured}
            aria-pressed={securityLevel !== null && securityLevel !== "under_attack"}
            onClick={() => void handleSecurityLevel("medium")}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-40 transition"
            style={
              securityLevel !== null && securityLevel !== "under_attack"
                ? {
                    background: "var(--status-safe-bg)",
                    borderColor: "var(--status-safe-border)",
                    color: "var(--status-safe)",
                  }
                : {
                    background: "transparent",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-secondary)",
                  }
            }
          >
            Normal (Medium)
          </button>
        </div>
      </div>

      <form
        onSubmit={(e) => void handleSave(e)}
        className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 gap-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div>
          <label className="block text-xs font-medium mb-1">
            Cloudflare API Token {cfg?.has_token ? "(Tersimpan — isi hanya jika ingin rotasi)" : "(Wajib)"}
          </label>
          <input
            type="password"
            autoComplete="new-password"
            placeholder={cfg?.has_token ? "••••••••••••••••••••••••" : "Tempel API Token Scoped (Zone WAF, DNS, Cache)"}
            value={apiToken}
            onChange={(e) => setApiToken(e.target.value)}
            className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <div>
          <label className="block text-xs font-medium mb-1">
            Zone ID (32 karakter hex) {cfg?.zone_id_masked ? `· Saat ini: ${cfg.zone_id_masked}` : ""}
          </label>
          <input
            type="password"
            autoComplete="off"
            placeholder={cfg?.zone_id_masked || "Contoh: 023e105f4ecef8ad9ca31a8372d0c353"}
            value={zoneId}
            onChange={(e) => setZoneId(e.target.value)}
            className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <div>
          <label className="block text-xs font-medium mb-1">Nama Domain Zone (Opsional)</label>
          <input
            type="text"
            placeholder="webmu.dev"
            value={zoneName}
            onChange={(e) => setZoneName(e.target.value)}
            className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <div>
          <label className="block text-xs font-medium mb-1">
            Account ID (Opsional, untuk R2) {cfg?.account_id_masked ? `· ${cfg.account_id_masked}` : ""}
          </label>
          <input
            type="password"
            autoComplete="off"
            placeholder={cfg?.account_id_masked || "32 karakter hex Account ID"}
            value={accountId}
            onChange={(e) => setAccountId(e.target.value)}
            className="w-full h-10 px-3 rounded-lg border text-sm font-mono"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <div className="md:col-span-2 flex flex-wrap gap-5 pt-1">
          <label className="inline-flex items-center gap-2 text-xs cursor-pointer">
            <input type="checkbox" checked={syncIps} onChange={(e) => setSyncIps(e.target.checked)} />
            <span>Auto-sync IPS Ban/Unban IP ke Cloudflare Edge Firewall</span>
          </label>
          <label className="inline-flex items-center gap-2 text-xs cursor-pointer">
            <input type="checkbox" checked={autoProxied} onChange={(e) => setAutoProxied(e.target.checked)} />
            <span>Aktifkan Proxy Cloudflare (Awan Oranye) saat Auto-buat A Record</span>
          </label>
        </div>
        <div className="md:col-span-2 flex justify-end">
          <button
            type="submit"
            disabled={busy}
            className="h-10 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Save className="w-4 h-4" />
            {busy ? "Menyimpan..." : "Simpan Kredensial Terenkripsi"}
          </button>
        </div>
      </form>
    </div>
  );
}
