import { ArrowLeft, Download, ExternalLink, Save, ShieldCheck } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type DnsProviderItem, type PhpSettings, type SiteDetail } from "../api";
import { SiteRuntimeControlCard } from "../components/SiteRuntimeControlCard";
import { ErrorState, SkeletonCard, StatusBadge, type ToastKind } from "../components/UiPrimitives";
import { DatabasesPage } from "./DatabasesPage";
import { SiteCronTab, SiteFilesTab } from "./SiteFilesCronTab";
import { SiteSecurityTab, SiteSshFtpTab } from "./SiteSecuritySshTab";
import { SiteLogsTab, SiteVhostTab } from "./SiteVhostLogsTab";

type DetailTab =
  | "settings"
  | "vhost"
  | "databases"
  | "ssl"
  | "security"
  | "ssh_ftp"
  | "files"
  | "crons"
  | "logs";

const TABS: Array<{ id: DetailTab; label: string }> = [
  { id: "settings", label: "Settings" },
  { id: "vhost", label: "Vhost" },
  { id: "databases", label: "Databases" },
  { id: "ssl", label: "SSL/TLS" },
  { id: "security", label: "Security" },
  { id: "ssh_ftp", label: "SSH/FTP" },
  { id: "files", label: "File Manager" },
  { id: "crons", label: "Cron Jobs" },
  { id: "logs", label: "Logs" },
];

export function SiteDetailPage({
  siteId,
  onBack,
  onToast,
}: {
  siteId: string;
  onBack: () => void;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [site, setSite] = useState<SiteDetail | null>(null);
  const [tab, setTab] = useState<DetailTab>("settings");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  // Domain & PHP settings form state
  const [docRoot, setDocRoot] = useState("");
  const [phpVer, setPhpVer] = useState("8.3");
  const [php, setPhp] = useState<PhpSettings>({
    memory_limit: "512M",
    max_execution_time: 60,
    max_input_time: 60,
    max_input_vars: 10000,
    post_max_size: "64M",
    upload_max_filesize: "64M",
    extra_directives: "",
  });

  // 1-Click App Installer state
  const [installPreset, setInstallPreset] = useState("wordpress");
  const [installOverwrite, setInstallOverwrite] = useState(true);
  const [installAutoDb, setInstallAutoDb] = useState(true);
  const [installPostRun, setInstallPostRun] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [wpStatus, setWpStatus] = useState<{
    installed_version: string | null;
    latest_version: string | null;
    update_available: boolean;
  } | null>(null);
  const [installResult, setInstallResult] = useState<{
    message: string;
    files_created: string[];
    db_created: boolean;
    db_name: string | null;
    db_user: string | null;
  } | null>(null);

  // SSL state
  const [dnsList, setDnsList] = useState<DnsProviderItem[]>([]);
  const [sslAction, setSslAction] = useState<"acme" | "custom">("acme");
  const [sslMode, setSslMode] = useState<"http01" | "dns01_wildcard">("http01");
  const [dnsId, setDnsId] = useState("");
  const [certPem, setCertPem] = useState("");
  const [keyPem, setKeyPem] = useState("");
  const [chainPem, setChainPem] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [s, d] = await Promise.all([api.siteGet(siteId), api.dnsProvidersList()]);
      setSite(s);
      setDocRoot(s.doc_root);
      if (s.runtime_type !== "proxy") setInstallPreset(s.runtime_type);
      if (s.runtime_type === "wordpress") {
        api.siteWpStatus(s.id).then(setWpStatus).catch(() => setWpStatus(null));
      } else {
        setWpStatus(null);
      }
      if (s.php_version) setPhpVer(s.php_version);
      if (s.php_settings) setPhp(s.php_settings);
      setDnsList(d.items);
      if (d.items.length > 0) setDnsId((prev) => prev || d.items[0].id);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat detail site");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void load();
  }, [load]);

  async function saveSettings(e: FormEvent) {
    e.preventDefault();
    if (!site) return;
    setSaving(true);
    try {
      await api.siteUpdateSettings(site.id, {
        doc_root: docRoot.trim(),
        php_version: site.runtime_type === "php" || site.runtime_type === "wordpress" ? phpVer : undefined,
        php_settings: site.runtime_type === "php" || site.runtime_type === "wordpress" ? php : undefined,
      });
      onToast("success", "Pengaturan site & PHP-FPM disimpan secara atomic.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan pengaturan");
    } finally {
      setSaving(false);
    }
  }

  async function handleIssueSsl(e: FormEvent) {
    e.preventDefault();
    if (!site) return;
    setSaving(true);
    try {
      await api.issueCert(site.id, sslMode, sslMode === "dns01_wildcard" ? dnsId || undefined : undefined);
      onToast("success", `SSL ${sslMode} aktif untuk ${site.domain}.`);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menerbitkan SSL");
    } finally {
      setSaving(false);
    }
  }

  if (loading && !site) return <SkeletonCard rows={6} />;
  if (error && !site) return <ErrorState message={error} onRetry={load} />;
  if (!site) return null;

  async function handleInstallApp() {
    if (!site) return;
    setInstalling(true);
    setInstallResult(null);
    try {
      const res = await api.siteInstallApp(site.id, {
        preset: installPreset,
        overwrite: installOverwrite,
        auto_create_db: installPreset === "wordpress" ? installAutoDb : false,
        run_post_install: installPostRun,
      });
      setInstallResult(res);
      onToast("success", res.message);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memasang aplikasi");
    } finally {
      setInstalling(false);
    }
  }

  async function handleUpdateWordPress() {
    if (!site) return;
    setInstalling(true);
    setInstallResult(null);
    try {
      const res = await api.siteInstallApp(site.id, {
        preset: "wordpress_update",
        overwrite: true,
        auto_create_db: false,
        run_post_install: false,
      });
      setInstallResult(res);
      onToast("success", res.message);
      api.siteWpStatus(site.id).then(setWpStatus).catch(() => {});
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memperbarui WordPress Core");
    } finally {
      setInstalling(false);
    }
  }

  return (
    <div className="space-y-6">
      {/* Header Strip ala CloudPanel */}
      <div
        className="rounded-xl border p-4 flex flex-wrap items-center gap-x-8 gap-y-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <button
          type="button"
          onClick={onBack}
          className="min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer shrink-0 active:scale-[0.98]"
          style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
        >
          <ArrowLeft className="w-4 h-4" /> Sites
        </button>

        <div className="min-w-0">
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>Domain</p>
          <a
            href={`${site.ssl_mode === "none" ? "http" : "https"}://${site.domain}`}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 font-semibold text-sm hover:underline truncate max-w-full"
            style={{ color: "var(--accent-primary)" }}
            title={`Buka ${site.domain} di tab baru`}
          >
            <span className="truncate">{site.domain}</span>
            <ExternalLink className="w-3.5 h-3.5 shrink-0" />
          </a>
        </div>

        <div className="shrink-0">
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>Site User</p>
          <p className="font-mono text-xs pt-0.5">{site.tenant_name}</p>
        </div>

        <div className="min-w-0">
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>Runtime</p>
          <div className="pt-1 flex flex-wrap items-center gap-1.5">
            <span className="inline-flex whitespace-nowrap">
              <StatusBadge
                label={
                  site.runtime_type === "wordpress"
                    ? `WordPress · PHP ${site.php_version ?? "8.3"}`
                    : site.php_version
                      ? `PHP ${site.php_version}`
                      : site.runtime_type.toUpperCase()
                }
                tone="ok"
              />
            </span>
            <span className="inline-flex whitespace-nowrap">
              <StatusBadge
                label={site.ssl_mode === "none" ? "HTTP" : "HTTPS (SSL)"}
                tone={site.ssl_mode === "none" ? "neutral" : "ok"}
              />
            </span>
            {site.runtime_type === "wordpress" && wpStatus?.installed_version && (
              <span className="inline-flex whitespace-nowrap">
                <StatusBadge
                  label={
                    wpStatus.update_available && wpStatus.latest_version
                      ? `WP v${wpStatus.installed_version} → v${wpStatus.latest_version}`
                      : `WP v${wpStatus.installed_version} (Terbaru)`
                  }
                  tone={wpStatus.update_available ? "warn" : "ok"}
                />
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Kontrol Runtime Node.js Terisolasi */}
      {site.runtime_type === "nodejs" && (
        <SiteRuntimeControlCard siteId={site.id} domain={site.domain} onToast={onToast} />
      )}

      {/* Notifikasi Update WordPress Terbaru */}
      {site.runtime_type === "wordpress" && wpStatus?.update_available && (
        <div
          className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
          style={{ background: "var(--bg-surface)", borderColor: "var(--accent-primary)" }}
        >
          <div className="space-y-0.5">
            <p className="text-sm font-semibold">
              Update WordPress Terbaru Tersedia (v{wpStatus.installed_version} &rarr; v{wpStatus.latest_version})
            </p>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Perbarui WordPress Core langsung dari panel. Folder <span className="font-mono">wp-content/</span> dan <span className="font-mono">wp-config.php</span> tetap aman dan tidak ditimpa.
            </p>
          </div>
          <button
            type="button"
            disabled={installing}
            onClick={() => void handleUpdateWordPress()}
            className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-60 active:scale-[0.98]"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Download className="w-4 h-4" />
            {installing ? "Memperbarui..." : `Update ke v${wpStatus.latest_version}`}
          </button>
        </div>
      )}

      {/* Tab Bar */}
      <div
        className="flex gap-1 overflow-x-auto border-b pb-0"
        style={{ borderColor: "var(--border-subtle)" }}
        role="tablist"
      >
        {TABS.map((t) => {
          const active = tab === t.id;
          async function handleInstallApp() {
    if (!site) return;
    setInstalling(true);
    setInstallResult(null);
    try {
      const res = await api.siteInstallApp(site.id, {
        preset: installPreset,
        overwrite: installOverwrite,
        auto_create_db: installPreset === "wordpress" ? installAutoDb : false,
        run_post_install: installPostRun,
      });
      setInstallResult(res);
      onToast("success", res.message);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memasang aplikasi");
    } finally {
      setInstalling(false);
    }
  }

  async function handleUpdateWordPress() {
    if (!site) return;
    setInstalling(true);
    setInstallResult(null);
    try {
      const res = await api.siteInstallApp(site.id, {
        preset: "wordpress_update",
        overwrite: true,
        auto_create_db: false,
        run_post_install: false,
      });
      setInstallResult(res);
      onToast("success", res.message);
      api.siteWpStatus(site.id).then(setWpStatus).catch(() => {});
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal memperbarui WordPress Core");
    } finally {
      setInstalling(false);
    }
  }

  return (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setTab(t.id)}
              className="min-h-11 px-4 text-sm font-medium whitespace-nowrap border-b-2 transition-colors cursor-pointer"
              style={{
                borderColor: active ? "var(--accent-primary)" : "transparent",
                color: active ? "var(--accent-primary)" : "var(--text-secondary)",
              }}
            >
              {t.label}
            </button>
          );
        })}
      </div>

      {/* Tab Settings (Domain Settings + PHP Settings) */}
      {tab === "settings" && (
        <form onSubmit={saveSettings} className="space-y-6">
          <div
            className="rounded-xl border p-5 space-y-4"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <h2 className="text-base font-semibold">Domain Settings</h2>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium mb-1">Domain Name</label>
                <input
                  type="text"
                  readOnly
                  value={site.domain}
                  className="w-full h-12 px-3 rounded-lg border text-sm opacity-75"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Root Directory *</label>
                <input
                  type="text"
                  required
                  value={docRoot}
                  onChange={(e) => setDocRoot(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border font-mono text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
            </div>
            <div className="flex justify-end">
              <button
                type="submit"
                disabled={saving}
                className="min-h-12 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Save className="w-4 h-4" /> Save
              </button>
            </div>
          </div>

          {(site.runtime_type === "php" || site.runtime_type === "wordpress") && (
            <div
              className="rounded-xl border p-5 space-y-4"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <h2 className="text-base font-semibold">PHP Settings</h2>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-medium mb-1">PHP Version *</label>
                  <select
                    value={phpVer}
                    onChange={(e) => setPhpVer(e.target.value)}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {["8.5", "8.4", "8.3", "8.2", "8.1", "8.0", "7.4", "5.6"].map((v) => (
                      <option key={v} value={v}>
                        PHP {v}{v === "8.5" ? " (Terbaru)" : v === "5.6" || v === "7.4" ? " (Legacy EOL)" : ""}
                      </option>
                    ))}
                  </select>
                </div>
                <div />
                <div>
                  <label className="block text-xs font-medium mb-1">memory_limit *</label>
                  <select
                    value={php.memory_limit}
                    onChange={(e) => setPhp({ ...php, memory_limit: e.target.value })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {["128M", "256M", "512M", "1024M", "2048M"].map((v) => (
                      <option key={v} value={v}>{v}</option>
                    ))}
                  </select>
                  <p className="text-xs mt-1" style={{ color: "var(--text-muted)" }}>
                    Batas maksimum memori per skrip PHP.
                  </p>
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">max_execution_time (detik) *</label>
                  <input
                    type="number"
                    min={30}
                    max={600}
                    value={php.max_execution_time}
                    onChange={(e) => setPhp({ ...php, max_execution_time: Number(e.target.value) })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                  <p className="text-xs mt-1" style={{ color: "var(--text-muted)" }}>
                    Batas waktu eksekusi skrip (30–600 detik).
                  </p>
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">max_input_time (detik) *</label>
                  <input
                    type="number"
                    min={30}
                    max={600}
                    value={php.max_input_time}
                    onChange={(e) => setPhp({ ...php, max_input_time: Number(e.target.value) })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">max_input_vars *</label>
                  <input
                    type="number"
                    min={1000}
                    max={50000}
                    value={php.max_input_vars}
                    onChange={(e) => setPhp({ ...php, max_input_vars: Number(e.target.value) })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">post_max_size *</label>
                  <select
                    value={php.post_max_size}
                    onChange={(e) => setPhp({ ...php, post_max_size: e.target.value })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {["16M", "32M", "64M", "128M", "256M", "512M"].map((v) => (
                      <option key={v} value={v}>{v}</option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">upload_max_filesize *</label>
                  <select
                    value={php.upload_max_filesize}
                    onChange={(e) => setPhp({ ...php, upload_max_filesize: e.target.value })}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {["16M", "32M", "64M", "128M", "256M", "512M"].map((v) => (
                      <option key={v} value={v}>{v}</option>
                    ))}
                  </select>
                </div>
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Additional Configuration Directives</label>
                <textarea
                  rows={4}
                  placeholder={"date.timezone=UTC;\ndisplay_errors=off;"}
                  value={php.extra_directives}
                  onChange={(e) => setPhp({ ...php, extra_directives: e.target.value })}
                  className="w-full p-3 rounded-lg border font-mono text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={saving}
                  className="min-h-12 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  <Save className="w-4 h-4" /> Save PHP Settings
                </button>
              </div>
            </div>
          )}

          {/* 1-Click App Installer */}
          <div
            className="rounded-xl border p-5 space-y-4"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-base font-semibold">1-Click App Installer &amp; Runtime Bootstrapper</h2>
                <p className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
                  Unduh &amp; pasang WordPress Core resmi (lengkap wp-admin, wp-content, wp-includes, 8 salt wp-config.php &amp; Auto-DB) atau starter proyek siap jalan untuk Node.js, Rust, Python, PHP, dan Static.
                </p>
              </div>
              <StatusBadge label={installPreset.toUpperCase()} tone="ok" />
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium mb-1">Preset Aplikasi / Runtime</label>
                <select
                  value={installPreset}
                  onChange={(e) => setInstallPreset(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <option value="wordpress">WordPress Core (Latest Official + Auto-DB)</option>
                  <option value="nodejs">Node.js App Starter (server.js + /healthz)</option>
                  <option value="rust">Rust App Starter (Cargo.toml + src/main.rs)</option>
                  <option value="python">Python App Starter (app.py + requirements.txt)</option>
                  <option value="php">PHP App Starter (index.php + .env.example)</option>
                  <option value="static">Static Web Starter (HTML + CSS + JS)</option>
                </select>
              </div>
              <div className="flex flex-col justify-center gap-2 text-xs">
                <label className="inline-flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={installOverwrite}
                    onChange={(e) => setInstallOverwrite(e.target.checked)}
                  />
                  <span>Timpa file starter lama (Overwrite)</span>
                </label>
                {installPreset === "wordpress" && (
                  <label className="inline-flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={installAutoDb}
                      onChange={(e) => setInstallAutoDb(e.target.checked)}
                    />
                    <span>Otomatis buat Database MariaDB &amp; isi kredensial wp-config.php</span>
                  </label>
                )}
                {(installPreset === "nodejs" || installPreset === "python") && (
                  <label className="inline-flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={installPostRun}
                      onChange={(e) => setInstallPostRun(e.target.checked)}
                    />
                    <span>Jalankan post-install ({installPreset === "nodejs" ? "npm install" : "python3 -m venv .venv"})</span>
                  </label>
                )}
              </div>
            </div>

            {installResult && (
              <div
                className="rounded-lg border p-3 text-xs space-y-1"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
              >
                <p className="font-medium" style={{ color: "var(--text-primary)" }}>{installResult.message}</p>
                {installResult.db_name && (
                  <p className="font-mono" style={{ color: "var(--text-secondary)" }}>
                    Database: {installResult.db_name} · User: {installResult.db_user}{installResult.db_created ? " (baru dibuat & terenkripsi)" : " (eksisting)"}
                  </p>
                )}
                {installResult.files_created.length > 0 && (
                  <p className="font-mono" style={{ color: "var(--text-muted)" }}>
                    Terpasang: {installResult.files_created.join(", ")}
                  </p>
                )}
              </div>
            )}

            <div className="flex flex-wrap justify-end gap-2">
              {site.runtime_type === "wordpress" && (
                <button
                  type="button"
                  disabled={installing}
                  onClick={handleUpdateWordPress}
                  className="min-h-12 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-60 active:scale-[0.98]"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)", background: "var(--bg-canvas)" }}
                >
                  <Download className="w-4 h-4" />
                  {installing ? "Memperbarui..." : "Update WordPress Core"}
                </button>
              )}
              <button
                type="button"
                disabled={installing}
                onClick={handleInstallApp}
                className="min-h-12 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-60 active:scale-[0.98]"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Download className="w-4 h-4" />
                {installing
                  ? "Memasang Aplikasi..."
                  : installPreset === "wordpress"
                    ? "Install WordPress Core"
                    : `Install Starter ${installPreset.toUpperCase()}`}
              </button>
            </div>
          </div>
        </form>
      )}

      {/* Tab Vhost */}
      {tab === "vhost" && <SiteVhostTab siteId={site.id} domain={site.domain} onToast={onToast} />}

      {tab === "logs" && <SiteLogsTab siteId={site.id} domain={site.domain} onToast={onToast} />}

      {tab === "databases" && (
        <DatabasesPage siteId={site.id} fixedTenantId={site.tenant_id} onToast={onToast} />
      )}

      {tab === "ssl" && (
        <div className="space-y-4 max-w-2xl">
          <div
            className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="flex items-center gap-2.5">
              <ShieldCheck className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
              <div>
                <p className="text-sm font-semibold">Status Sertifikat — {site.domain}</p>
                <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Kedaluwarsa:{" "}
                  {site.ssl_expires_at
                    ? new Date(site.ssl_expires_at).toLocaleDateString("id-ID", {
                        day: "2-digit",
                        month: "short",
                        year: "numeric",
                      })
                    : "Belum diterbitkan"}
                </p>
              </div>
            </div>
            <StatusBadge label={site.ssl_mode} tone={site.ssl_mode === "none" ? "warn" : "ok"} />
          </div>

          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => setSslAction("acme")}
              className="h-9 px-3.5 rounded-lg border text-xs font-medium cursor-pointer"
              style={{
                background: sslAction === "acme" ? "var(--accent-primary)" : "var(--bg-surface)",
                borderColor: sslAction === "acme" ? "var(--accent-primary)" : "var(--border-strong)",
                color: sslAction === "acme" ? "var(--bg-surface)" : "var(--text-primary)",
              }}
            >
              Let&apos;s Encrypt (ACME)
            </button>
            <button
              type="button"
              onClick={() => setSslAction("custom")}
              className="h-9 px-3.5 rounded-lg border text-xs font-medium cursor-pointer"
              style={{
                background: sslAction === "custom" ? "var(--accent-primary)" : "var(--bg-surface)",
                borderColor: sslAction === "custom" ? "var(--accent-primary)" : "var(--border-strong)",
                color: sslAction === "custom" ? "var(--bg-surface)" : "var(--text-primary)",
              }}
            >
              Import Custom Certificate
            </button>
          </div>

          {sslAction === "acme" ? (
            <form
              onSubmit={handleIssueSsl}
              className="rounded-xl border p-5 space-y-4"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div>
                <label className="block text-xs font-medium mb-1">Metode Validasi</label>
                <select
                  value={sslMode}
                  onChange={(e) => setSslMode(e.target.value as "http01" | "dns01_wildcard")}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <option value="http01">ACME HTTP-01</option>
                  <option value="dns01_wildcard">DNS-01 Wildcard (Cloudflare)</option>
                </select>
              </div>
              {sslMode === "dns01_wildcard" && (
                <div>
                  <label className="block text-xs font-medium mb-1">DNS Provider</label>
                  <select
                    value={dnsId}
                    onChange={(e) => setDnsId(e.target.value)}
                    className="w-full h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {dnsList.map((d) => (
                      <option key={d.id} value={d.id}>{d.name}</option>
                    ))}
                  </select>
                </div>
              )}
              <button
                type="submit"
                disabled={saving}
                className="min-h-11 px-5 rounded-lg text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                {saving ? "Menerbitkan..." : "Terbitkan / Perbarui SSL"}
              </button>
            </form>
          ) : (
            <form
              onSubmit={async (e) => {
                e.preventDefault();
                setSaving(true);
                try {
                  await api.siteImportCert(site.id, {
                    cert_pem: certPem,
                    key_pem: keyPem,
                    chain_pem: chainPem,
                  });
                  onToast("success", `Custom SSL untuk ${site.domain} berhasil diimpor (key 0600).`);
                  setCertPem("");
                  setKeyPem("");
                  setChainPem("");
                  await load();
                } catch (err) {
                  onToast("error", err instanceof Error ? err.message : "Gagal mengimpor sertifikat");
                } finally {
                  setSaving(false);
                }
              }}
              className="rounded-xl border p-5 space-y-4"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div>
                <label className="block text-xs font-medium mb-1">Certificate (PEM) *</label>
                <textarea
                  rows={4}
                  required
                  placeholder="-----BEGIN CERTIFICATE-----"
                  value={certPem}
                  onChange={(e) => setCertPem(e.target.value)}
                  className="w-full p-3 rounded-lg border font-mono text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Private Key (PEM, izin 0600) *</label>
                <textarea
                  rows={4}
                  required
                  placeholder="-----BEGIN PRIVATE KEY-----"
                  value={keyPem}
                  onChange={(e) => setKeyPem(e.target.value)}
                  className="w-full p-3 rounded-lg border font-mono text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Certificate Chain (opsional)</label>
                <textarea
                  rows={3}
                  placeholder="-----BEGIN CERTIFICATE-----"
                  value={chainPem}
                  onChange={(e) => setChainPem(e.target.value)}
                  className="w-full p-3 rounded-lg border font-mono text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <button
                type="submit"
                disabled={saving}
                className="min-h-11 px-5 rounded-lg text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                {saving ? "Mengimpor..." : "Import Custom Certificate"}
              </button>
            </form>
          )}
        </div>
      )}

      {tab === "security" && <SiteSecurityTab siteId={site.id} domain={site.domain} onToast={onToast} />}
      {tab === "ssh_ftp" && <SiteSshFtpTab siteId={site.id} domain={site.domain} onToast={onToast} />}
      {tab === "files" && <SiteFilesTab siteId={site.id} onToast={onToast} />}
      {tab === "crons" && <SiteCronTab siteId={site.id} onToast={onToast} />}
    </div>
  );
}
