import { Container, KeyRound, Play, Plus, RefreshCw, RotateCw, ShieldCheck, Square, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type ComposeProjectItem, type ContainerItem, type RegistryItem, type TenantItem } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

const SAMPLE_COMPOSE = `services:
  app:
    image: nginx:alpine
    ports:
      - "127.0.0.1:8091:80"
    volumes:
      - app_data:/usr/share/nginx/html
`;

export function DockerPage({ onToast }: { onToast: (kind: ToastKind, msg: string) => void }) {
  const [tab, setTab] = useState<"projects" | "containers" | "registries">("projects");
  const [projects, setProjects] = useState<ComposeProjectItem[]>([]);
  const [containers, setContainers] = useState<ContainerItem[]>([]);
  const [containerErr, setContainerErr] = useState("");
  const [registries, setRegistries] = useState<RegistryItem[]>([]);
  const [tenants, setTenants] = useState<TenantItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [tenantId, setTenantId] = useState("");
  const [projName, setProjName] = useState("");
  const [yaml, setYaml] = useState(SAMPLE_COMPOSE);
  const [policyMsg, setPolicyMsg] = useState("");

  const [regName, setRegName] = useState("");
  const [regUrl, setRegUrl] = useState("ghcr.io");
  const [regUser, setRegUser] = useState("");
  const [regPass, setRegPass] = useState("");
  const [delProject, setDelProject] = useState<ComposeProjectItem | null>(null);
  const [rmContainer, setRmContainer] = useState<ContainerItem | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [p, r, t] = await Promise.all([api.composeProjectsList(), api.registriesList(), api.tenantsList()]);
      setProjects(p.items);
      setRegistries(r.items);
      setTenants(t.items);
      if (t.items.length > 0 && !tenantId) setTenantId(t.items[0].id);
      try {
        const c = await api.containersList();
        setContainers(c.items);
        setContainerErr("");
      } catch (ce) {
        setContainerErr(ce instanceof Error ? ce.message : "Docker daemon tidak tersedia");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat modul Docker");
    } finally {
      setLoading(false);
    }
  }, [tenantId]);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleCheckPolicy() {
    setPolicyMsg("");
    setBusy(true);
    try {
      const res = await api.validateCompose(yaml, tenantId || undefined);
      setPolicyMsg(`LOLOS POLICY (${res.services.join(", ")})`);
      onToast("success", "Compose YAML lolos policy SEC-T05 & SEC-T09.");
    } catch {
      setPolicyMsg("REJECTED_POLICY: privileged/host-mount/port 0.0.0.0 dilarang.");
      onToast("error", "Compose ditolak oleh Policy Validator.");
    } finally {
      setBusy(false);
    }
  }

  async function handleDeploy(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.deployCompose(projName.trim().toLowerCase(), yaml, tenantId || undefined);
      setProjName("");
      onToast("success", "Compose project dideploy (bind 127.0.0.1).");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Deploy Compose ditolak");
    } finally {
      setBusy(false);
    }
  }

  async function handleAction(id: string, action: "start" | "stop" | "restart" | "remove") {
    setBusy(true);
    try {
      await api.containerAction(id, action);
      onToast("success", `Aksi '${action}' berhasil.`);
      setRmContainer(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Aksi kontainer gagal");
    } finally {
      setBusy(false);
    }
  }

  async function handleAddRegistry(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.createRegistry({
        tenant_id: tenantId || undefined,
        name: regName.trim(),
        registry_url: regUrl.trim(),
        username: regUser.trim(),
        password: regPass,
      });
      setRegName("");
      setRegUser("");
      setRegPass("");
      onToast("success", "Kredensial registry disimpan terenkripsi.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan registry");
    } finally {
      setBusy(false);
    }
  }

  if (loading && projects.length === 0 && tenants.length === 0) return <SkeletonCard rows={5} />;
  if (error && projects.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-2">
          {(
            [
              ["projects", `Compose Projects (${projects.length})`],
              ["containers", `Containers (${containers.length})`],
              ["registries", `Registries (${registries.length})`],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className="min-h-12 md:min-h-10 px-4 rounded-lg border text-sm font-medium cursor-pointer"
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
        <button
          type="button"
          onClick={load}
          className="min-h-12 md:min-h-10 px-3 rounded-lg border inline-flex items-center gap-2 text-sm cursor-pointer"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
        >
          <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
          Refresh
        </button>
      </div>

      {tab === "projects" && (
        <div className="space-y-4">
          <form
            onSubmit={handleDeploy}
            className="rounded-xl border p-5 space-y-4"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="flex items-center gap-2">
              <ShieldCheck className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
              <h2 className="text-base font-semibold">Deploy Compose (Default-Deny Policy & Anti-Bypass 127.0.0.1)</h2>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium mb-1">Tenant</label>
                <select
                  value={tenantId}
                  onChange={(e) => setTenantId(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  {tenants.map((t) => (
                    <option key={t.id} value={t.id}>{t.name}</option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Project Name</label>
                <input
                  type="text"
                  required
                  placeholder="webstack"
                  value={projName}
                  onChange={(e) => setProjName(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">docker-compose.yml</label>
              <textarea
                rows={7}
                value={yaml}
                onChange={(e) => setYaml(e.target.value)}
                className="w-full p-3 rounded-lg border font-mono text-xs"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </div>
            {policyMsg && (
              <p className="text-xs font-mono" style={{ color: "var(--accent-primary)" }}>{policyMsg}</p>
            )}
            <div className="flex flex-wrap justify-end gap-2">
              <button
                type="button"
                disabled={busy || tenants.length === 0}
                onClick={() => void handleCheckPolicy()}
                className="min-h-12 px-4 rounded-lg border text-sm font-medium cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                Cek Policy
              </button>
              <button
                type="submit"
                disabled={busy || tenants.length === 0}
                className="min-h-12 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Plus className="w-4 h-4" /> Deploy Compose
              </button>
            </div>
          </form>

          {projects.length === 0 ? (
            <EmptyState
              icon={<Container className="w-6 h-6" />}
              title="Belum ada Compose Project"
              description="Port kontainer wajib bind ke 127.0.0.1 dan bebas mount docker.sock/host root."
            />
          ) : (
            <div className="grid grid-cols-1 gap-3">
              {projects.map((p) => (
                <div
                  key={p.id}
                  className="rounded-xl border p-4 flex items-center justify-between gap-3"
                  style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
                >
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-sm">{p.project_name}</span>
                      <StatusBadge label={p.status} tone="ok" />
                      <StatusBadge label={p.internal_network} />
                    </div>
                    <p className="text-xs font-mono mt-1" style={{ color: "var(--text-muted)" }}>
                      tenant: {p.tenant_name}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => setDelProject(p)}
                    className="p-2 rounded cursor-pointer"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "containers" &&
        (containerErr ? (
          <ErrorState title="Docker Daemon Tidak Terjangkau" message={containerErr} onRetry={load} />
        ) : containers.length === 0 ? (
          <EmptyState
            icon={<Container className="w-6 h-6" />}
            title="Belum ada kontainer terkelola"
            description="Hanya kontainer berlabel cpanelrust.managed=true yang ditampilkan di sini."
          />
        ) : (
          <div className="grid grid-cols-1 gap-3">
            {containers.map((c) => (
              <div
                key={c.id}
                className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-sm font-semibold truncate">{c.name}</span>
                    <StatusBadge label={c.state} tone={c.state === "running" ? "ok" : "warn"} />
                  </div>
                  <p className="text-xs font-mono truncate" style={{ color: "var(--text-muted)" }}>
                    {c.image} · {c.status}
                  </p>
                </div>
                <div className="flex items-center gap-1.5">
                  <button type="button" aria-label="Start" onClick={() => void handleAction(c.id, "start")} className="p-2.5 rounded-lg border cursor-pointer" style={{ borderColor: "var(--border-strong)" }}><Play className="w-4 h-4" /></button>
                  <button type="button" aria-label="Stop" onClick={() => void handleAction(c.id, "stop")} className="p-2.5 rounded-lg border cursor-pointer" style={{ borderColor: "var(--border-strong)" }}><Square className="w-4 h-4" /></button>
                  <button type="button" aria-label="Restart" onClick={() => void handleAction(c.id, "restart")} className="p-2.5 rounded-lg border cursor-pointer" style={{ borderColor: "var(--border-strong)" }}><RotateCw className="w-4 h-4" /></button>
                  <button type="button" aria-label="Remove" onClick={() => setRmContainer(c)} className="p-2.5 rounded-lg border cursor-pointer" style={{ borderColor: "var(--border-strong)" }}><Trash2 className="w-4 h-4" /></button>
                </div>
              </div>
            ))}
          </div>
        ))}

      {tab === "registries" && (
        <div className="space-y-4">
          <form
            onSubmit={handleAddRegistry}
            className="rounded-xl border p-4 grid grid-cols-1 md:grid-cols-5 gap-3 items-end"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div>
              <label className="block text-xs font-medium mb-1">Label</label>
              <input type="text" required placeholder="GHCR" value={regName} onChange={(e) => setRegName(e.target.value)} className="w-full h-12 px-3 rounded-lg border text-sm" style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }} />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Registry URL</label>
              <input type="text" required value={regUrl} onChange={(e) => setRegUrl(e.target.value)} className="w-full h-12 px-3 rounded-lg border text-sm" style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }} />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Username</label>
              <input type="text" required value={regUser} onChange={(e) => setRegUser(e.target.value)} className="w-full h-12 px-3 rounded-lg border text-sm" style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }} />
            </div>
            <div>
              <label className="block text-xs font-medium mb-1">Token / Password</label>
              <PasswordInput
                allowGenerate={false}
                required
                minLength={6}
                value={regPass}
                onChange={setRegPass}
                onCopied={() => onToast("success", "Password registry disalin.")}
              />
            </div>
            <button type="submit" disabled={busy} className="min-h-12 px-4 rounded-lg text-sm font-medium cursor-pointer" style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}>Simpan</button>
          </form>

          {registries.length === 0 ? (
            <EmptyState icon={<KeyRound className="w-6 h-6" />} title="Belum ada Private Registry" description="Kredensial registry disimpan terenkripsi AES-256-GCM." />
          ) : (
            <div className="rounded-xl border divide-y" style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}>
              {registries.map((r) => (
                <div key={r.id} className="px-4 py-3 flex items-center justify-between text-sm">
                  <div>
                    <p className="font-medium">{r.name} ({r.registry_url})</p>
                    <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>user: {r.username} · terenkripsi</p>
                  </div>
                  <button type="button" onClick={() => void api.deleteRegistry(r.id).then(load)} className="p-2 cursor-pointer" style={{ color: "var(--text-secondary)" }}><Trash2 className="w-4 h-4" /></button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      <ConfirmModal
        open={delProject != null}
        title={`Hapus project ${delProject?.project_name ?? ""}?`}
        description="Catatan Compose Project akan dihapus dari database panel."
        confirmLabel="Hapus Project"
        busy={busy}
        onCancel={() => setDelProject(null)}
        onConfirm={() => {
          if (!delProject) return;
          void api.deleteComposeProject(delProject.id).then(() => {
            setDelProject(null);
            return load();
          });
        }}
      />

      <ConfirmModal
        open={rmContainer != null}
        title={`Hapus kontainer ${rmContainer?.name ?? ""}?`}
        description="Kontainer akan dihentikan dan dihapus oleh agentd."
        confirmLabel="Hapus Kontainer"
        busy={busy}
        onCancel={() => setRmContainer(null)}
        onConfirm={() => rmContainer && void handleAction(rmContainer.id, "remove")}
      />
    </div>
  );
}
