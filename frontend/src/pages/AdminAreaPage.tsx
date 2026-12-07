import { Globe, KeyRound, Plus, Power, RefreshCw, RotateCw, Save, Server, Trash2, Users, X } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type AdminUserItem, type InstanceInfo, type SiteItem, type TenantItem } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export function AdminUsersTab({
  currentUserId,
  onToast,
}: {
  currentUserId: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [users, setUsers] = useState<AdminUserItem[]>([]);
  const [tenants, setTenants] = useState<TenantItem[]>([]);
  const [sites, setSites] = useState<SiteItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [formOpen, setFormOpen] = useState(false);

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<"system_admin" | "tenant_admin" | "site_manager" | "tenant_member">("site_manager");
  const [tenantId, setTenantId] = useState("");
  const [assignedSiteIds, setAssignedSiteIds] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [delTarget, setDelTarget] = useState<AdminUserItem | null>(null);
  const [pwTarget, setPwTarget] = useState<AdminUserItem | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [sitesTarget, setSitesTarget] = useState<AdminUserItem | null>(null);
  const [editSiteIds, setEditSiteIds] = useState<string[]>([]);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [uRes, tRes, sRes] = await Promise.all([api.adminUsersList(), api.tenantsList(), api.sitesList()]);
      setUsers(uRes.items);
      setTenants(tRes.items);
      setSites(sRes.items);
      if (tRes.items.length > 0 && !tenantId) setTenantId(tRes.items[0].id);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat daftar pengguna");
    } finally {
      setLoading(false);
    }
  }, [tenantId]);

  useEffect(() => {
    void load();
  }, [load]);

  function toggleSiteId(list: string[], id: string): string[] {
    return list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
  }

  async function handleCreate(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.adminUserCreate({
        username: username.trim().toLowerCase(),
        password,
        role,
        tenant_id: role === "system_admin" ? null : tenantId || null,
        assigned_site_ids:
          role === "site_manager" || role === "tenant_member" ? assignedSiteIds : undefined,
      });
      onToast("success", `User ${username} (${role}) berhasil dibuat.`);
      setUsername("");
      setPassword("");
      setAssignedSiteIds([]);
      setFormOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat user");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveUserSites(e: FormEvent) {
    e.preventDefault();
    if (!sitesTarget) return;
    setBusy(true);
    try {
      await api.adminUserUpdateSites(sitesTarget.id, editSiteIds);
      onToast("success", `Akses domain untuk ${sitesTarget.username} diperbarui.`);
      setSitesTarget(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan akses domain");
    } finally {
      setBusy(false);
    }
  }

  async function handleResetPw(e: FormEvent) {
    e.preventDefault();
    if (!pwTarget) return;
    setBusy(true);
    try {
      await api.adminUserPassword(pwTarget.id, newPassword);
      onToast("success", `Password ${pwTarget.username} diperbarui.`);
      setPwTarget(null);
      setNewPassword("");
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengubah password");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!delTarget) return;
    setBusy(true);
    try {
      await api.adminUserDelete(delTarget.id);
      onToast("info", `User ${delTarget.username} dihapus.`);
      setDelTarget(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus user");
    } finally {
      setBusy(false);
    }
  }

  if (loading && users.length === 0) return <SkeletonCard rows={4} />;
  if (error && users.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Kelola akun panel, peran RBAC, dan reset password.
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
            <Plus className="w-4 h-4" /> Add User
          </button>
        </div>
      </div>

      {formOpen && (
        <form
          onSubmit={(e) => void handleCreate(e)}
          className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          <div>
            <label className="block text-xs font-medium mb-1">Username</label>
            <input
              type="text"
              required
              placeholder="operator1"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Password (min. 12 karakter)</label>
            <PasswordInput
              required
              minLength={12}
              value={password}
              onChange={setPassword}
              onCopied={() => onToast("success", "Password user disalin.")}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Peran (Role)</label>
            <select
              value={role}
              onChange={(e) => {
                setRole(e.target.value as "system_admin" | "tenant_admin" | "site_manager" | "tenant_member");
                setAssignedSiteIds([]);
              }}
              className="w-full h-11 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="system_admin">Admin — Full Access Server</option>
              <option value="tenant_admin">Tenant Owner — Semua Site di 1 Tenant</option>
              <option value="site_manager">Pengelola Web — Terbatas Per Domain</option>
              <option value="tenant_member">User — Read-Only</option>
            </select>
          </div>
          {role !== "system_admin" && (
            <div>
              <label className="block text-xs font-medium mb-1">Tenant</label>
              <select
                value={tenantId}
                onChange={(e) => {
                  setTenantId(e.target.value);
                  setAssignedSiteIds([]);
                }}
                className="w-full h-11 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                {tenants.map((t) => (
                  <option key={t.id} value={t.id}>{t.name}</option>
                ))}
              </select>
            </div>
          )}
          {(role === "site_manager" || role === "tenant_member") && (
            <div className="md:col-span-2">
              <label className="block text-xs font-medium mb-1.5">
                Batasan Akses Domain {role === "site_manager" ? "(Wajib pilih min. 1 domain)" : "(Opsional — kosongkan untuk semua domain di tenant)"}
              </label>
              <div
                className="rounded-lg border p-3 flex flex-wrap gap-2"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
              >
                {sites.filter((s) => !tenantId || s.tenant_id === tenantId).length === 0 ? (
                  <span className="text-xs" style={{ color: "var(--text-muted)" }}>
                    Belum ada site pada tenant ini.
                  </span>
                ) : (
                  sites
                    .filter((s) => !tenantId || s.tenant_id === tenantId)
                    .map((s) => {
                      const checked = assignedSiteIds.includes(s.id);
                      return (
                        <label
                          key={s.id}
                          className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg border text-xs font-mono cursor-pointer select-none"
                          style={{
                            borderColor: checked ? "var(--accent-primary)" : "var(--border-subtle)",
                            background: checked ? "var(--bg-surface-elevated)" : "var(--bg-surface)",
                            color: "var(--text-primary)",
                          }}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => setAssignedSiteIds((prev) => toggleSiteId(prev, s.id))}
                          />
                          {s.domain}
                        </label>
                      );
                    })
                )}
              </div>
            </div>
          )}
          <div className="md:col-span-2 flex justify-end gap-2">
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
              className="h-10 px-5 rounded-lg text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              Buat User
            </button>
          </div>
        </form>
      )}

      {users.length === 0 ? (
        <EmptyState icon={<Users className="w-6 h-6" />} title="Belum ada user" description="Tambahkan user panel baru." />
      ) : (
        <div
          className="rounded-xl border divide-y"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          {users.map((u) => (
            <div key={u.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <div className="space-y-0.5">
                <div className="flex items-center gap-2">
                  <span className="font-mono text-sm font-semibold">{u.username}</span>
                  <StatusBadge label={u.role} tone={u.role === "system_admin" ? "ok" : "neutral"} />
                  {u.id === currentUserId && <StatusBadge label="Anda" tone="ok" />}
                </div>
                <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                  status: {u.status}
                  {(u.assigned_site_ids?.length ?? 0) > 0 && (
                    <>
                      {" · domain: "}
                      {u.assigned_site_ids
                        ?.map((sid) => sites.find((s) => s.id === sid)?.domain ?? sid.slice(0, 8))
                        .join(", ")}
                    </>
                  )}
                </p>
              </div>
              <div className="flex items-center gap-2">
                {(u.role === "site_manager" || u.role === "tenant_member") && (
                  <button
                    type="button"
                    onClick={() => {
                      setSitesTarget(u);
                      setEditSiteIds(u.assigned_site_ids ?? []);
                    }}
                    className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <Globe className="w-3.5 h-3.5" /> Atur Domain
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => {
                    setPwTarget(u);
                    setNewPassword("");
                  }}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <KeyRound className="w-3.5 h-3.5" /> Reset Password
                </button>
                <button
                  type="button"
                  disabled={u.id === currentUserId}
                  onClick={() => setDelTarget(u)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer disabled:opacity-40"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                >
                  <Trash2 className="w-3.5 h-3.5" /> Hapus
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {pwTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(0, 0, 0, 0.55)" }}
        >
          <form
            onSubmit={(e) => void handleResetPw(e)}
            className="w-full max-w-md rounded-xl border p-5 space-y-4 shadow-xl"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold">Reset Password — {pwTarget.username}</h3>
              <button type="button" onClick={() => setPwTarget(null)} aria-label="Tutup" className="p-1 cursor-pointer">
                <X className="w-4 h-4" />
              </button>
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Password Baru (min. 12 karakter)</label>
              <PasswordInput
                required
                minLength={12}
                value={newPassword}
                onChange={setNewPassword}
                onCopied={() => onToast("success", "Password baru disalin.")}
              />
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setPwTarget(null)}
                className="h-10 px-4 rounded-lg border text-sm cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={busy}
                className="h-10 px-4 rounded-lg text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                Simpan Password
              </button>
            </div>
          </form>
        </div>
      )}

      {sitesTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(0, 0, 0, 0.55)" }}
        >
          <form
            onSubmit={(e) => void handleSaveUserSites(e)}
            className="w-full max-w-md rounded-xl border p-5 space-y-4 shadow-xl"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold">Atur Akses Domain — {sitesTarget.username}</h3>
              <button type="button" onClick={() => setSitesTarget(null)} aria-label="Tutup" className="p-1 cursor-pointer">
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="space-y-2 max-h-64 overflow-y-auto">
              {sites
                .filter((s) => !sitesTarget.tenant_id || s.tenant_id === sitesTarget.tenant_id)
                .map((s) => {
                  const checked = editSiteIds.includes(s.id);
                  return (
                    <label
                      key={s.id}
                      className="flex items-center gap-2.5 px-3 py-2 rounded-lg border text-sm font-mono cursor-pointer"
                      style={{
                        borderColor: checked ? "var(--accent-primary)" : "var(--border-subtle)",
                        background: "var(--bg-canvas)",
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => setEditSiteIds((prev) => toggleSiteId(prev, s.id))}
                      />
                      <span>{s.domain}</span>
                    </label>
                  );
                })}
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setSitesTarget(null)}
                className="h-10 px-4 rounded-lg border text-sm cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={busy}
                className="h-10 px-4 rounded-lg text-sm font-medium cursor-pointer"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                Simpan Domain
              </button>
            </div>
          </form>
        </div>
      )}

      <ConfirmModal
        open={delTarget != null}
        title={`Hapus user ${delTarget?.username ?? ""}?`}
        description="Sesi aktif dan kredensial user ini akan dicabut permanen."
        confirmLabel="Hapus User"
        busy={busy}
        onCancel={() => setDelTarget(null)}
        onConfirm={confirmDelete}
      />
    </div>
  );
}

export function AdminInstanceTab({
  onToast,
}: {
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [info, setInfo] = useState<InstanceInfo | null>(null);
  const [timezone, setTimezone] = useState("Asia/Jakarta");
  const [panelDomain, setPanelDomain] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [restarting, setRestarting] = useState<string | null>(null);
  const [phpVersions, setPhpVersions] = useState<
    Array<{ version: string; installed: boolean; service_status: string; socket_path: string; eol: boolean }>
  >([]);
  const [installingPhp, setInstallingPhp] = useState<string | null>(null);
  const [sslResult, setSslResult] = useState<{
    ok: boolean;
    panelUrl?: string;
    message: string;
  } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [res, phpRes] = await Promise.all([
        api.adminInstanceGet(),
        api.adminPhpVersions().catch(() => ({ items: [] })),
      ]);
      setInfo(res);
      setPhpVersions(phpRes.items);
      setTimezone(res.timezone);
      setPanelDomain(res.panel_domain);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat info instance");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleRestart(name: string, action: "start" | "stop" | "restart" = "restart") {
    setRestarting(name);
    try {
      const res = await api.adminServiceRestart(name, action);
      onToast("success", res.message);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : `Gagal ${action} ${name}`);
    } finally {
      setRestarting(null);
    }
  }

  async function handleInstallPhp(ver: string) {
    setInstallingPhp(ver);
    try {
      const res = await api.adminInstallPhpVersion(ver);
      onToast("success", res.message);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : `Gagal memasang PHP ${ver}`);
    } finally {
      setInstallingPhp(null);
    }
  }

  async function handleSaveSettings(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setSslResult(null);
    try {
      const res = await api.adminInstanceUpdate(timezone.trim(), panelDomain.trim());
      if (!res.ok) {
        const msg = res.message || "Gagal mengonfigurasi domain & SSL panel";
        setSslResult({ ok: false, message: msg });
        onToast("error", msg);
        return;
      }
      const msg = res.message || "Pengaturan instance disimpan.";
      setSslResult({ ok: true, panelUrl: res.panel_url, message: msg });
      onToast("success", msg);
      await load();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Gagal menyimpan pengaturan";
      setSslResult({ ok: false, message: msg });
      onToast("error", msg);
    } finally {
      setSaving(false);
    }
  }

  if (loading && !info) return <SkeletonCard rows={5} />;
  if (error && !info) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-5">
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Server className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-base font-semibold">Services Control (Managed via agentd)</h2>
          </div>
          <button
            type="button"
            onClick={() => void load()}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Refresh
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {(info?.services ?? []).map((sv) => (
            <div
              key={sv.name}
              className="rounded-lg border p-3.5 flex items-center justify-between gap-3"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              <div className="space-y-0.5 min-w-0">
                <p className="font-mono text-sm font-semibold">{sv.name}</p>
                <div className="flex items-center gap-1.5">
                  <StatusBadge label={sv.status} tone={sv.status === "active" ? "ok" : "warn"} />
                </div>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                {sv.status === "active" ? (
                  sv.name !== "nginx" &&
                  sv.name !== "postgresql" && (
                    <button
                      type="button"
                      disabled={restarting === sv.name}
                      onClick={() => void handleRestart(sv.name, "stop")}
                      className="h-9 px-2.5 rounded-lg border inline-flex items-center gap-1 text-xs font-medium cursor-pointer disabled:opacity-50"
                      style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                      title={`Matikan ${sv.name}`}
                    >
                      <Power className="w-3.5 h-3.5" />
                      Off
                    </button>
                  )
                ) : (
                  <button
                    type="button"
                    disabled={restarting === sv.name}
                    onClick={() => void handleRestart(sv.name, "start")}
                    className="h-9 px-2.5 rounded-lg inline-flex items-center gap-1 text-xs font-medium cursor-pointer disabled:opacity-50"
                    style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                    title={`Nyalakan ${sv.name}`}
                  >
                    <Power className="w-3.5 h-3.5" />
                    On
                  </button>
                )}
                <button
                  type="button"
                  disabled={restarting === sv.name}
                  onClick={() => void handleRestart(sv.name, "restart")}
                  className="h-9 px-2.5 rounded-lg border inline-flex items-center gap-1 text-xs font-medium cursor-pointer disabled:opacity-50"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <RotateCw className={`w-3.5 h-3.5 ${restarting === sv.name ? "animate-spin" : ""}`} />
                  Restart
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* PHP-FPM Versions & Monitoring (5.6 - 8.5) */}
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div>
          <h2 className="text-base font-semibold">PHP-FPM Versions &amp; Monitoring (5.6 – 8.5)</h2>
          <p className="text-xs mt-0.5" style={{ color: "var(--text-muted)" }}>
            Pantau status socket PHP-FPM, pasang versi terbaru (8.5) atau legacy (5.6 / 7.4 untuk aplikasi lama), dan restart service langsung.
          </p>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          {phpVersions.map((pv) => (
            <div
              key={pv.version}
              className="rounded-lg border p-3.5 flex flex-col justify-between gap-3"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              <div className="space-y-1">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-sm font-semibold">PHP {pv.version}</span>
                  {pv.eol && <StatusBadge label="Legacy EOL" tone="warn" />}
                  {pv.version === "8.5" && <StatusBadge label="Terbaru" tone="ok" />}
                </div>
                <StatusBadge
                  label={pv.installed ? pv.service_status : "Belum Terpasang"}
                  tone={pv.service_status === "active" ? "ok" : pv.installed ? "warn" : "neutral"}
                />
                <p className="font-mono text-[11px] truncate" style={{ color: "var(--text-muted)" }}>
                  {pv.socket_path}
                </p>
              </div>
              {pv.installed ? (
                <button
                  type="button"
                  disabled={restarting === `php${pv.version}-fpm`}
                  onClick={() => void handleRestart(`php${pv.version}-fpm`)}
                  className="h-9 px-3 rounded-lg border inline-flex items-center justify-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <RotateCw className={`w-3.5 h-3.5 ${restarting === `php${pv.version}-fpm` ? "animate-spin" : ""}`} />
                  Restart FPM
                </button>
              ) : (
                <button
                  type="button"
                  disabled={installingPhp === pv.version}
                  onClick={() => void handleInstallPhp(pv.version)}
                  className="h-9 px-3 rounded-lg inline-flex items-center justify-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  {installingPhp === pv.version ? "Memasang..." : `Install PHP ${pv.version}`}
                </button>
              )}
            </div>
          ))}
        </div>
      </div>

      <form
        onSubmit={(e) => void handleSaveSettings(e)}
        className="rounded-xl border p-5 space-y-4 max-w-2xl"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <h2 className="text-base font-semibold">Instance & Panel Settings</h2>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium mb-1">Server Timezone</label>
            <select
              value={timezone}
              onChange={(e) => setTimezone(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              {["Asia/Jakarta", "Asia/Makassar", "Asia/Jayapura", "Asia/Singapore", "UTC"].map((tz) => (
                <option key={tz} value={tz}>{tz}</option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Panel Custom Domain (opsional)</label>
            <input
              type="text"
              placeholder="cp.domainanda.id"
              value={panelDomain}
              onChange={(e) => setPanelDomain(e.target.value)}
              className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
        </div>
        {sslResult && (
          <div
            className="rounded-lg border px-4 py-3 text-sm space-y-1"
            style={{
              background: "var(--bg-canvas)",
              borderColor: sslResult.ok ? "var(--accent-primary)" : "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          >
            <p className="font-medium">{sslResult.message}</p>
            {sslResult.ok && sslResult.panelUrl && (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Akses panel melalui HTTPS:{" "}
                <a
                  href={sslResult.panelUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="underline font-medium"
                  style={{ color: "var(--accent-primary)" }}
                >
                  {sslResult.panelUrl}
                </a>
              </p>
            )}
          </div>
        )}
        <button
          type="submit"
          disabled={saving}
          className="h-10 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Save className="w-4 h-4" />
          {saving
            ? panelDomain.trim()
              ? "Menyiapkan Nginx & SSL Let's Encrypt..."
              : "Menyimpan..."
            : "Simpan Pengaturan"}
        </button>
      </form>
    </div>
  );
}
