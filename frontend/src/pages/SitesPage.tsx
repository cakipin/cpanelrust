import { ExternalLink, Globe, KeyRound, Plus, RefreshCw, Settings2, ShieldCheck, Trash2, Users } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import {
  api,
  type DnsProviderItem,
  type SiteItem,
  type TenantItem,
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

import { SiteDetailPage } from "./SiteDetailPage";

type RuntimeChoice = "php" | "wordpress" | "nodejs" | "rust" | "python" | "static" | "proxy";

const RUNTIME_META: Record<RuntimeChoice, { label: string; scaffold: string; defaultPort?: string }> = {
  php: { label: "PHP-FPM (Generic / Laravel)", scaffold: "index.php + PHP-FPM pool" },
  wordpress: { label: "WordPress (Auto-Install)", scaffold: "wp-config.php + index.php + Nginx hardening" },
  nodejs: { label: "Node.js (Express / Next.js)", scaffold: "package.json + server.js + systemd unit", defaultPort: "3000" },
  rust: { label: "Rust (Axum / Actix / Binary)", scaffold: "Cargo.toml + src/main.rs + systemd unit", defaultPort: "8081" },
  python: { label: "Python (FastAPI / Django)", scaffold: "requirements.txt + app.py + systemd unit", defaultPort: "8000" },
  static: { label: "Static HTML / SPA", scaffold: "index.html starter" },
  proxy: { label: "Reverse Proxy (127.0.0.1 / Docker)", scaffold: "Nginx WebSocket proxy", defaultPort: "3000" },
};

function isPhpRuntime(r: RuntimeChoice): boolean {
  return r === "php" || r === "wordpress";
}

function isPortRuntime(r: RuntimeChoice): boolean {
  return r === "nodejs" || r === "rust" || r === "python" || r === "proxy";
}

export function SitesPage({
  userRole,
  onToast,
}: {
  userRole?: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const canManageTenant = !userRole || userRole === "system_admin" || userRole === "tenant_admin";
  const [selectedSiteId, setSelectedSiteId] = useState<string | null>(null);
  const [tab, setTab] = useState<"sites" | "tenants" | "dns">("sites");
  const [sites, setSites] = useState<SiteItem[]>([]);
  const [tenants, setTenants] = useState<TenantItem[]>([]);
  const [dnsProviders, setDnsProviders] = useState<DnsProviderItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  // Wizard tambah site 2 langkah
  const [wizardOpen, setWizardOpen] = useState(false);
  const [step, setStep] = useState<1 | 2>(1);
  const [tenantId, setTenantId] = useState("");
  const [domain, setDomain] = useState("");
  const [runtime, setRuntime] = useState<RuntimeChoice>("php");
  const [phpVersion, setPhpVersion] = useState("8.3");
  const [proxyPort, setProxyPort] = useState("3000");
  const [autoInstall, setAutoInstall] = useState(true);
  const [autoCfDns, setAutoCfDns] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  // Form tenant & DNS
  const [newTenantName, setNewTenantName] = useState("");
  const [dnsName, setDnsName] = useState("");
  const [dnsToken, setDnsToken] = useState("");

  // Modal hapus (verifikasi 2 tahap) & SSL
  const [deleteTarget, setDeleteTarget] = useState<SiteItem | null>(null);
  const [deleteStep, setDeleteStep] = useState<1 | 2>(1);
  const [deleteConfirmDomain, setDeleteConfirmDomain] = useState("");
  const [sslTarget, setSslTarget] = useState<SiteItem | null>(null);
  const [sslMode, setSslMode] = useState<"http01" | "dns01_wildcard">("http01");
  const [sslDnsId, setSslDnsId] = useState("");

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [s, t, d] = await Promise.all([
        api.sitesList(),
        api.tenantsList(),
        api.dnsProvidersList(),
      ]);
      setSites(s.items);
      setTenants(t.items);
      setDnsProviders(d.items);
      if (t.items.length > 0 && !tenantId) {
        setTenantId(t.items[0].id);
      }
      if (d.items.length > 0 && !sslDnsId) {
        setSslDnsId(d.items[0].id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat data web hosting");
    } finally {
      setLoading(false);
    }
  }, [tenantId, sslDnsId]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  async function handleCreateSite(e: FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    try {
      await api.createSite({
        tenant_id: tenantId || undefined,
        domain: domain.trim().toLowerCase(),
        runtime_type: runtime,
        php_version: isPhpRuntime(runtime) ? phpVersion : undefined,
        proxy_port: isPortRuntime(runtime) ? Number(proxyPort) : undefined,
        auto_install: runtime !== "proxy" ? autoInstall : false,
        auto_cloudflare_dns: autoCfDns,
      });
      onToast("success", `Site ${domain} berhasil diprovision.`);
      setWizardOpen(false);
      setStep(1);
      setDomain("");
      await loadAll();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat site");
    } finally {
      setSubmitting(false);
    }
  }

  async function confirmDeleteSite() {
    if (!deleteTarget) return;
    if (deleteStep === 1 || deleteConfirmDomain.trim() !== deleteTarget.domain) return;
    setSubmitting(true);
    try {
      await api.deleteSite(deleteTarget.id);
      onToast("info", `Site ${deleteTarget.domain} beserta file & SSL dihapus permanen.`);
      setDeleteTarget(null);
      setDeleteStep(1);
      setDeleteConfirmDomain("");
      await loadAll();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus site");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleIssueSsl(e: FormEvent) {
    e.preventDefault();
    if (!sslTarget) return;
    setSubmitting(true);
    try {
      await api.issueCert(
        sslTarget.id,
        sslMode,
        sslMode === "dns01_wildcard" ? sslDnsId || undefined : undefined,
      );
      onToast("success", `SSL ${sslMode} aktif untuk ${sslTarget.domain}.`);
      setSslTarget(null);
      await loadAll();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menerbitkan SSL");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCreateTenant(e: FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    try {
      const t = await api.createTenant(newTenantName.trim().toLowerCase());
      setTenantId(t.id);
      setNewTenantName("");
      onToast("success", `Tenant ${t.name} dibuat.`);
      await loadAll();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat tenant");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCreateDns(e: FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    try {
      await api.createDnsProvider(dnsName.trim(), dnsToken.trim(), tenantId || undefined);
      setDnsName("");
      setDnsToken("");
      onToast("success", "DNS Provider Cloudflare disimpan terenkripsi.");
      await loadAll();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan DNS provider");
    } finally {
      setSubmitting(false);
    }
  }

  if (selectedSiteId) {
    return (
      <SiteDetailPage
        siteId={selectedSiteId}
        onBack={() => {
          setSelectedSiteId(null);
          void loadAll();
        }}
        onToast={onToast}
      />
    );
  }

  if (loading && sites.length === 0 && tenants.length === 0) {
    return <SkeletonCard rows={5} />;
  }

  if (error && sites.length === 0) {
    return <ErrorState message={error} onRetry={loadAll} />;
  }

  return (
    <div className="space-y-6">
      {/* Sub-navigasi & tombol aksi */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-2">
          {(
            canManageTenant
              ? ([
                  ["sites", "Sites"],
                  ["tenants", `Tenants (${tenants.length})`],
                  ["dns", `DNS Providers (${dnsProviders.length})`],
                ] as const)
              : ([["sites", "Sites"]] as const)
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className="min-h-12 md:min-h-10 px-4 rounded-lg border text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
              style={{
                background: tab === id ? "var(--accent-primary)" : "var(--bg-surface)",
                borderColor: tab === id ? "var(--accent-primary)" : "var(--border-strong)",
                color: tab === id ? "var(--bg-surface)" : "var(--text-primary)",
              }}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={loadAll}
            className="min-h-12 md:min-h-10 px-3 rounded-lg border inline-flex items-center gap-2 text-sm cursor-pointer"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          {tab === "sites" && canManageTenant && (
            <button
              type="button"
              onClick={() => {
                setWizardOpen((v) => !v);
                setStep(1);
              }}
              className="min-h-12 md:min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-sm font-medium active:scale-[0.98] cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Plus className="w-4 h-4" />
              Tambah Site
            </button>
          )}
        </div>
      </div>

      {/* Wizard 2 Langkah */}
      {tab === "sites" && wizardOpen && (
        <form
          onSubmit={handleCreateSite}
          className="rounded-xl border p-5 space-y-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          <div className="flex items-center justify-between">
            <h2 className="text-base font-semibold">
              Wizard Tambah Site — Langkah {step} / 2
            </h2>
            <button
              type="button"
              onClick={() => setWizardOpen(false)}
              className="text-xs underline cursor-pointer"
              style={{ color: "var(--text-secondary)" }}
            >
              Tutup
            </button>
          </div>

          {tenants.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--accent-primary)" }}>
              Buat Tenant terlebih dahulu di tab Tenants sebelum menambah Site.
            </p>
          ) : step === 1 ? (
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div>
                <label className="block text-xs font-medium mb-1">Tenant</label>
                <select
                  value={tenantId}
                  onChange={(e) => setTenantId(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  {tenants.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name} (UID {t.linux_uid ?? "-"})
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Domain (FQDN)</label>
                <input
                  type="text"
                  required
                  placeholder="app.example.com"
                  value={domain}
                  onChange={(e) => setDomain(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Tipe Runtime</label>
                <select
                  value={runtime}
                  onChange={(e) => {
                    const next = e.target.value as RuntimeChoice;
                    setRuntime(next);
                    if (RUNTIME_META[next].defaultPort) {
                      setProxyPort(RUNTIME_META[next].defaultPort!);
                    }
                  }}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  {(Object.keys(RUNTIME_META) as RuntimeChoice[]).map((k) => (
                    <option key={k} value={k}>
                      {RUNTIME_META[k].label}
                    </option>
                  ))}
                </select>
              </div>
              <div className="md:col-span-3 flex justify-end">
                <button
                  type="button"
                  disabled={!domain.trim()}
                  onClick={() => setStep(2)}
                  className="min-h-12 px-5 rounded-lg text-sm font-medium cursor-pointer disabled:opacity-50"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  Lanjut ke Langkah 2
                </button>
              </div>
            </div>
          ) : (
            <div className="space-y-4">
              {isPhpRuntime(runtime) && (
                <div>
                  <label className="block text-xs font-medium mb-1">Versi PHP</label>
                  <select
                    value={phpVersion}
                    onChange={(e) => setPhpVersion(e.target.value)}
                    className="w-full max-w-xs h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    {["8.5", "8.4", "8.3", "8.2", "8.1", "8.0", "7.4", "5.6"].map((v) => (
                      <option key={v} value={v}>
                        PHP {v}{v === "8.5" ? " (Terbaru)" : v === "5.6" || v === "7.4" ? " (Legacy EOL)" : ""}
                      </option>
                    ))}
                  </select>
                </div>
              )}
              {isPortRuntime(runtime) && (
                <div>
                  <label className="block text-xs font-medium mb-1">Port Aplikasi Lokal (127.0.0.1)</label>
                  <input
                    type="number"
                    min={1024}
                    max={65535}
                    required
                    value={proxyPort}
                    onChange={(e) => setProxyPort(e.target.value)}
                    className="w-full max-w-xs h-12 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                </div>
              )}
              {runtime !== "proxy" && (
                <label className="inline-flex items-center gap-2 text-xs cursor-pointer">
                  <input
                    type="checkbox"
                    checked={autoInstall}
                    onChange={(e) => setAutoInstall(e.target.checked)}
                  />
                  <span>
                    {runtime === "wordpress"
                      ? "Auto-Install WordPress Core resmi + Auto-Create Database & wp-config.php (8 salts)"
                      : `Auto-Install paket starter ${RUNTIME_META[runtime].label} siap jalan`}
                  </span>
                </label>
              )}
              <label className="inline-flex items-center gap-2 text-xs cursor-pointer">
                <input
                  type="checkbox"
                  checked={autoCfDns}
                  onChange={(e) => setAutoCfDns(e.target.checked)}
                />
                <span>Auto-buat A Record di Cloudflare DNS (jika Cloudflare Edge sudah dikonfigurasi)</span>
              </label>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Ringkasan: <strong>{domain}</strong> · Runtime <strong>{RUNTIME_META[runtime].label}</strong>
                {isPhpRuntime(runtime) ? ` (PHP ${phpVersion})` : isPortRuntime(runtime) ? ` (127.0.0.1:${proxyPort})` : ""} · Auto-Generate: <span className="font-mono">{RUNTIME_META[runtime].scaffold}</span>
              </p>
              <div className="flex justify-between gap-3">
                <button
                  type="button"
                  onClick={() => setStep(1)}
                  className="min-h-12 px-4 rounded-lg border text-sm cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  Kembali
                </button>
                <button
                  type="submit"
                  disabled={submitting}
                  className="min-h-12 px-5 rounded-lg text-sm font-medium cursor-pointer disabled:opacity-60"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  {submitting ? "Membuat Site..." : "Buat & Provision Site"}
                </button>
              </div>
            </div>
          )}
        </form>
      )}

      {/* Tab Sites */}
      {tab === "sites" &&
        (sites.length === 0 ? (
          <EmptyState
            icon={<Globe className="w-6 h-6" />}
            title="Belum ada site"
            description="Klik Tambah Site untuk membuat vhost Nginx, PHP-FPM pool terisolasi, dan sertifikat SSL."
          />
        ) : (
          <div className="grid grid-cols-1 gap-3">
            {sites.map((s) => (
              <div
                key={s.id}
                className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-4"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
              >
                <div className="min-w-0 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <a
                      href={`${s.ssl_mode === "none" ? "http" : "https"}://${s.domain}`}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="inline-flex items-center gap-1.5 font-semibold text-sm truncate hover:underline"
                      style={{ color: "var(--accent-primary)" }}
                      title={`Buka ${s.domain} di tab baru`}
                    >
                      <span className="truncate">{s.domain}</span>
                      <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                    </a>
                    <StatusBadge label={s.status} tone={s.status === "active" ? "ok" : "warn"} />
                    <StatusBadge label={s.php_version ? `PHP ${s.php_version}` : s.runtime_type} />
                    <StatusBadge
                      label={s.ssl_mode === "none" ? "HTTP" : `SSL: ${s.ssl_mode}`}
                      tone={s.ssl_mode === "none" ? "neutral" : "ok"}
                    />
                  </div>
                  <p className="text-xs font-mono truncate" style={{ color: "var(--text-muted)" }}>
                    tenant: {s.tenant_name} · {s.doc_root}
                  </p>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => setSelectedSiteId(s.id)}
                    className="min-h-12 md:min-h-10 px-3 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
                    style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                  >
                    <Settings2 className="w-4 h-4" />
                    Manage
                  </button>
                  <button
                    type="button"
                    onClick={() => setSslTarget(s)}
                    className="min-h-12 md:min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <ShieldCheck className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
                    SSL
                  </button>
                  {canManageTenant && (
                    <button
                      type="button"
                      onClick={() => setDeleteTarget(s)}
                      aria-label={`Hapus ${s.domain}`}
                      className="min-h-12 md:min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
                      style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                    >
                      <Trash2 className="w-4 h-4" />
                      Hapus
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        ))}

      {/* Tab Tenants */}
      {tab === "tenants" && (
        <div className="space-y-4">
          <form
            onSubmit={handleCreateTenant}
            className="rounded-xl border p-4 flex flex-wrap items-end gap-3"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="flex-1 min-w-[200px]">
              <label className="block text-xs font-medium mb-1">Nama Tenant (huruf kecil, 3–32 karakter)</label>
              <input
                type="text"
                required
                placeholder="acme_web"
                value={newTenantName}
                onChange={(e) => setNewTenantName(e.target.value)}
                className="w-full h-12 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            <button
              type="submit"
              disabled={submitting}
              className="min-h-12 px-5 rounded-lg text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              Tambah Tenant
            </button>
          </form>

          {tenants.length === 0 ? (
            <EmptyState
              icon={<Users className="w-6 h-6" />}
              title="Belum ada tenant"
              description="Setiap website wajib dimiliki oleh satu tenant terisolasi (UID/GID dan cgroup v2)."
            />
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {tenants.map((t) => (
                <div
                  key={t.id}
                  className="rounded-xl border p-4 flex items-center justify-between"
                  style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <p className="font-semibold text-sm">{t.name}</p>
                    <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                      UID/GID {t.linux_uid ?? "-"}
                    </p>
                  </div>
                  <StatusBadge label={t.status} tone="ok" />
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Tab DNS Providers */}
      {tab === "dns" && (
        <div className="space-y-4">
          <form
            onSubmit={handleCreateDns}
            className="rounded-xl border p-4 grid grid-cols-1 md:grid-cols-3 gap-3 items-end"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div>
              <label className="block text-xs font-medium mb-1">Label Cloudflare</label>
              <input
                type="text"
                required
                placeholder="CF Production"
                value={dnsName}
                onChange={(e) => setDnsName(e.target.value)}
                className="w-full h-12 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">API Token (terenkripsi AES-256-GCM)</label>
              <PasswordInput
                allowGenerate={false}
                required
                placeholder="cf_token_..."
                value={dnsToken}
                onChange={setDnsToken}
                onCopied={() => onToast("success", "API Token disalin.")}
              />
            </div>
            <button
              type="submit"
              disabled={submitting}
              className="min-h-12 px-5 rounded-lg text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              Simpan Token DNS
            </button>
          </form>

          {dnsProviders.length === 0 ? (
            <EmptyState
              icon={<KeyRound className="w-6 h-6" />}
              title="Belum ada DNS Provider"
              description="Tambahkan API Token Cloudflare untuk menerbitkan SSL Wildcard via DNS-01."
            />
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {dnsProviders.map((d) => (
                <div
                  key={d.id}
                  className="rounded-xl border p-4 flex items-center justify-between"
                  style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <p className="font-semibold text-sm">{d.name}</p>
                    <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                      {d.provider_type} · terenkripsi
                    </p>
                  </div>
                  <StatusBadge label={d.status} tone="ok" />
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Modal SSL */}
      {sslTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(9, 13, 22, 0.55)" }}
          role="dialog"
          aria-modal="true"
        >
          <form
            onSubmit={handleIssueSsl}
            className="w-full max-w-md rounded-xl border p-6 space-y-4"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <h2 className="text-base font-semibold">Terbitkan SSL — {sslTarget.domain}</h2>
            <div>
              <label className="block text-xs font-medium mb-1">Metode Validasi ACME</label>
              <select
                value={sslMode}
                onChange={(e) => setSslMode(e.target.value as "http01" | "dns01_wildcard")}
                className="w-full h-12 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <option value="http01">HTTP-01 (Domain tunggal)</option>
                <option value="dns01_wildcard">DNS-01 Wildcard (Cloudflare)</option>
              </select>
            </div>
            {sslMode === "dns01_wildcard" && (
              <div>
                <label className="block text-xs font-medium mb-1">DNS Provider</label>
                <select
                  value={sslDnsId}
                  onChange={(e) => setSslDnsId(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  {dnsProviders.map((d) => (
                    <option key={d.id} value={d.id}>{d.name}</option>
                  ))}
                </select>
              </div>
            )}
            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setSslTarget(null)}
                className="min-h-12 px-4 rounded-lg border text-sm cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={submitting}
                className="min-h-12 px-4 rounded-lg text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                {submitting ? "Memproses..." : "Terbitkan SSL"}
              </button>
            </div>
          </form>
        </div>
      )}

      {deleteTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(9, 13, 22, 0.55)" }}
          role="dialog"
          aria-modal="true"
        >
          <div
            className="w-full max-w-md rounded-xl border p-6 space-y-4"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold">
                {deleteStep === 1
                  ? `Hapus site ${deleteTarget.domain}? (Tahap 1/2)`
                  : `Konfirmasi Akhir Hapus Site (Tahap 2/2)`}
              </h2>
            </div>

            {deleteStep === 1 ? (
              <>
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  Tindakan ini akan menghapus secara permanen:
                </p>
                <ul className="text-xs space-y-1 list-disc pl-5 font-mono" style={{ color: "var(--text-secondary)" }}>
                  <li>Vhost Nginx &amp; PHP-FPM pool ({deleteTarget.domain})</li>
                  <li>Sertifikat SSL/TLS milik site ini</li>
                  <li>Seluruh file website di {deleteTarget.doc_root}</li>
                </ul>
                <div className="flex justify-end gap-2 pt-2">
                  <button
                    type="button"
                    onClick={() => {
                      setDeleteTarget(null);
                      setDeleteStep(1);
                      setDeleteConfirmDomain("");
                    }}
                    className="min-h-11 px-4 rounded-lg border text-sm cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    Batal
                  </button>
                  <button
                    type="button"
                    onClick={() => setDeleteStep(2)}
                    className="min-h-11 px-4 rounded-lg text-sm font-medium cursor-pointer"
                    style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                  >
                    Lanjut ke Konfirmasi Akhir
                  </button>
                </div>
              </>
            ) : (
              <>
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  Ketik ulang nama domain <strong className="font-mono">{deleteTarget.domain}</strong> di bawah ini untuk mengonfirmasi penghapusan permanen:
                </p>
                <input
                  type="text"
                  autoFocus
                  placeholder={deleteTarget.domain}
                  value={deleteConfirmDomain}
                  onChange={(e) => setDeleteConfirmDomain(e.target.value)}
                  className="w-full h-11 px-3 rounded-lg border font-mono text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
                <div className="flex justify-end gap-2 pt-2">
                  <button
                    type="button"
                    disabled={submitting}
                    onClick={() => {
                      setDeleteStep(1);
                      setDeleteConfirmDomain("");
                    }}
                    className="min-h-11 px-4 rounded-lg border text-sm cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    Kembali
                  </button>
                  <button
                    type="button"
                    disabled={submitting || deleteConfirmDomain.trim() !== deleteTarget.domain}
                    onClick={() => void confirmDeleteSite()}
                    className="min-h-11 px-4 rounded-lg text-sm font-medium cursor-pointer disabled:opacity-40"
                    style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                  >
                    {submitting ? "Menghapus..." : "Hapus Permanen Site"}
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
