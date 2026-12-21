import {
  Check,
  Code2,
  Copy,
  KeyRound,
  Plus,
  Power,
  Save,
  ShieldAlert,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type BaasApiKey, type BaasProject, type DbResourceItem } from "../api";
import { ConfirmModal, EmptyState, ErrorState, SkeletonCard, StatusBadge, type ToastKind } from "./UiPrimitives";

export function DatabaseBaasTab({
  target,
  onToast,
}: {
  target: DbResourceItem;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [project, setProject] = useState<BaasProject | null>(null);
  const [keys, setKeys] = useState<BaasApiKey[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [statusInput, setStatusInput] = useState<"active" | "suspended">("active");
  const [maxRowsInput, setMaxRowsInput] = useState<number>(100);
  const [originsInput, setOriginsInput] = useState<string>("*");

  const [keyName, setKeyName] = useState("");
  const [keyRole, setKeyRole] = useState<"anon" | "service_role">("anon");
  const [revealedKeys, setRevealedKeys] = useState<Array<{ name: string; role: string; key: string }>>([]);
  const [copiedId, setCopiedId] = useState<string>("");

  const [revokeTarget, setRevokeTarget] = useState<BaasApiKey | null>(null);
  const [disableOpen, setDisableOpen] = useState(false);

  const load = useCallback(async () => {
    if (target.engine !== "postgresql") {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError("");
    try {
      const res = await api.baasGetByDatabase(target.id);
      setProject(res.project);
      setKeys(res.keys);
      if (res.project) {
        setStatusInput(res.project.status);
        setMaxRowsInput(res.project.max_rows_per_request);
        setOriginsInput(res.project.allowed_origins.join(", "));
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat konfigurasi Mini-BaaS");
    } finally {
      setLoading(false);
    }
  }, [target.id, target.engine]);

  useEffect(() => {
    void load();
  }, [load]);

  function copyText(id: string, value: string, label: string) {
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(value);
    }
    setCopiedId(id);
    onToast("success", `${label} disalin ke clipboard.`);
    window.setTimeout(() => setCopiedId(""), 2000);
  }

  async function handleEnable() {
    setBusy(true);
    try {
      const res = await api.baasEnable(target.id, { allowed_origins: ["*"], max_rows_per_request: 100 });
      setRevealedKeys(res.initial_keys.map((k) => ({ name: k.name, role: k.role, key: k.key })));
      onToast("success", "Mini-BaaS Auto-REST aktif! Simpan API key yang tampil satu kali ini.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengaktifkan Mini-BaaS");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveConfig(e: FormEvent) {
    e.preventDefault();
    if (!project) return;
    setBusy(true);
    try {
      const origins = originsInput
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      await api.baasUpdateProject(project.id, {
        status: statusInput,
        allowed_origins: origins.length > 0 ? origins : ["*"],
        max_rows_per_request: Math.max(1, Math.min(1000, maxRowsInput || 100)),
      });
      onToast("success", "Konfigurasi Mini-BaaS disimpan.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan konfigurasi Mini-BaaS");
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateKey(e: FormEvent) {
    e.preventDefault();
    if (!project || !keyName.trim()) return;
    setBusy(true);
    try {
      const res = await api.baasCreateKey(project.id, { name: keyName.trim(), role: keyRole });
      setRevealedKeys([{ name: res.key_meta.name, role: res.key_meta.role, key: res.key }]);
      setKeyName("");
      onToast("success", "API Key baru dibuat. Simpan key sekarang (hanya tampil satu kali).");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat API Key");
    } finally {
      setBusy(false);
    }
  }

  async function confirmRevoke() {
    if (!project || !revokeTarget) return;
    setBusy(true);
    try {
      await api.baasRevokeKey(project.id, revokeTarget.id);
      setRevokeTarget(null);
      onToast("info", "API Key berhasil dicabut.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mencabut API Key");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDisable() {
    if (!project) return;
    setBusy(true);
    try {
      await api.baasDisableProject(project.id);
      setDisableOpen(false);
      setRevealedKeys([]);
      onToast("info", "Mini-BaaS dinonaktifkan untuk database ini.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menonaktifkan Mini-BaaS");
    } finally {
      setBusy(false);
    }
  }

  if (target.engine !== "postgresql") {
    return (
      <div
        className="rounded-xl border p-6 flex items-start gap-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <ShieldAlert className="w-5 h-5 shrink-0 mt-0.5" style={{ color: "var(--status-warn)" }} />
        <div className="space-y-1 text-sm">
          <h3 className="font-semibold">Mini-BaaS Auto-REST Khusus PostgreSQL</h3>
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Database <code className="font-mono">{target.db_name}</code> menggunakan engine{" "}
            <code className="font-mono">{target.engine}</code>. Buat database PostgreSQL untuk mengaktifkan Auto-REST API &amp; API Key Manager.
          </p>
        </div>
      </div>
    );
  }

  if (loading) return <SkeletonCard rows={4} />;
  if (error) return <ErrorState message={error} onRetry={load} />;

  if (!project) {
    return (
      <div
        className="rounded-xl border p-6 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <EmptyState
          icon={<Sparkles className="w-6 h-6" />}
          title="Mini-BaaS Auto-REST Belum Aktif"
          description={`Aktifkan Auto-REST API instan (/baas/v1/...) untuk database PostgreSQL "${target.db_name}" lengkap dengan API Key anon (Read-Only) & service_role (Full CRUD).`}
        />
        <div className="flex justify-center">
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleEnable()}
            className="min-h-11 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50 transition active:scale-[0.98]"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Power className="w-4 h-4" />
            {busy ? "Mengaktifkan..." : "Aktifkan Mini-BaaS Auto-REST"}
          </button>
        </div>
      </div>
    );
  }

  const baseUrl = `${window.location.origin}${project.rest_base_path}`;
  const sampleGet = `curl -sS "${baseUrl}/nama_tabel?limit=20" \\\n  -H "apikey: <ANON_OR_SERVICE_KEY>"`;
  const samplePost = `curl -sS -X POST "${baseUrl}/nama_tabel" \\\n  -H "apikey: <SERVICE_ROLE_KEY>" \\\n  -H "Content-Type: application/json" \\\n  -d '{"nama":"Contoh"}'`;

  return (
    <div className="space-y-4">
      {/* One-time Secret Reveal Banner */}
      {revealedKeys.length > 0 && (
        <div
          className="rounded-xl border p-4 space-y-3"
          style={{ background: "var(--status-safe-bg)", borderColor: "var(--status-safe-border)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <p className="text-xs font-semibold" style={{ color: "var(--status-safe)" }}>
              Salin API Key Baru Sekarang (Hanya Ditampilkan Satu Kali — Disimpan sebagai Hash SHA-256)
            </p>
            <button
              type="button"
              onClick={() => setRevealedKeys([])}
              className="text-xs underline cursor-pointer"
              style={{ color: "var(--text-secondary)" }}
            >
              Tutup
            </button>
          </div>
          {revealedKeys.map((rk, idx) => (
            <div
              key={`${rk.name}-${idx}`}
              className="rounded-lg border p-3 flex flex-wrap items-center justify-between gap-2"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div className="min-w-0">
                <p className="text-xs font-medium">
                  {rk.name} <span className="font-mono opacity-75">({rk.role})</span>
                </p>
                <p className="font-mono text-xs break-all mt-0.5">{rk.key}</p>
              </div>
              <button
                type="button"
                onClick={() => copyText(`rev-${idx}`, rk.key, rk.name)}
                className="min-h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                {copiedId === `rev-${idx}` ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                Salin
              </button>
            </div>
          ))}
        </div>
      )}

      {/* Card 1: Project Config */}
      <form
        onSubmit={(e) => void handleSaveConfig(e)}
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">Konfigurasi Auto-REST Mini-BaaS</h3>
            <p className="text-xs font-mono mt-0.5" style={{ color: "var(--text-secondary)" }}>
              Base URL: {baseUrl}/{"{table}"}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <StatusBadge
              label={project.status === "active" ? "AKTIF" : "SUSPENDED"}
              tone={project.status === "active" ? "ok" : "warn"}
            />
            <button
              type="button"
              disabled={busy}
              onClick={() => setDisableOpen(true)}
              className="min-h-9 px-3 rounded-lg border text-xs cursor-pointer"
              style={{ borderColor: "var(--status-danger-border)", color: "var(--status-danger)" }}
            >
              Nonaktifkan
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          <div>
            <label className="block text-xs font-medium mb-1">Status Gateway</label>
            <select
              value={statusInput}
              onChange={(e) => setStatusInput(e.target.value as "active" | "suspended")}
              className="w-full h-10 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="active">Active</option>
              <option value="suspended">Suspended</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Maks. Baris / Request (1–1000)</label>
            <input
              type="number"
              min={1}
              max={1000}
              value={maxRowsInput}
              onChange={(e) => setMaxRowsInput(Number(e.target.value) || 100)}
              className="w-full h-10 px-3 rounded-lg border font-mono text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Allowed Origins (pisah koma)</label>
            <input
              type="text"
              value={originsInput}
              onChange={(e) => setOriginsInput(e.target.value)}
              placeholder="*, https://app.domain.com"
              className="w-full h-10 px-3 rounded-lg border font-mono text-xs"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
        </div>

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={busy}
            className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Save className="w-4 h-4" />
            {busy ? "Menyimpan..." : "Simpan Pengaturan"}
          </button>
        </div>
      </form>

      {/* Card 2: API Key Manager */}
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2">
          <KeyRound className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          <h3 className="text-sm font-semibold">API Key Manager ({keys.length})</h3>
        </div>

        <form onSubmit={(e) => void handleCreateKey(e)} className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
          <div className="md:col-span-2">
            <label className="block text-xs font-medium mb-1">Nama Key</label>
            <input
              type="text"
              required
              placeholder="Frontend App / Backend Worker"
              value={keyName}
              onChange={(e) => setKeyName(e.target.value)}
              className="w-full h-10 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Role Akses</label>
            <select
              value={keyRole}
              onChange={(e) => setKeyRole(e.target.value as "anon" | "service_role")}
              className="w-full h-10 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="anon">anon (Read-Only GET)</option>
              <option value="service_role">service_role (Full CRUD)</option>
            </select>
          </div>
          <button
            type="submit"
            disabled={busy || !keyName.trim()}
            className="min-h-10 px-4 rounded-lg inline-flex items-center justify-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Buat Key
          </button>
        </form>

        <div className="divide-y rounded-lg border" style={{ borderColor: "var(--border-subtle)" }}>
          {keys.map((k) => (
            <div key={k.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="space-y-0.5">
                <div className="flex items-center gap-2">
                  <span className="font-semibold text-sm">{k.name}</span>
                  <StatusBadge label={k.role} tone={k.role === "service_role" ? "warn" : "ok"} />
                  {k.revoked_at && <StatusBadge label="Dicabut" tone="warn" />}
                </div>
                <p className="font-mono" style={{ color: "var(--text-muted)" }}>
                  {k.key_prefix}••••••••
                </p>
              </div>
              {!k.revoked_at && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => setRevokeTarget(k)}
                  className="p-2 rounded-lg cursor-pointer"
                  style={{ color: "var(--status-danger)" }}
                  aria-label={`Cabut key ${k.name}`}
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              )}
            </div>
          ))}
        </div>
      </div>

      {/* Card 3: Quickstart Curl */}
      <div
        className="rounded-xl border p-5 space-y-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2">
          <Code2 className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          <h3 className="text-sm font-semibold">Contoh Penggunaan Auto-REST API</h3>
        </div>
        {[
          { id: "get", title: "GET (Read-Only — anon / service_role)", code: sampleGet },
          { id: "post", title: "POST (Insert — service_role only)", code: samplePost },
        ].map((ex) => (
          <div key={ex.id} className="space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span style={{ color: "var(--text-secondary)" }}>{ex.title}</span>
              <button
                type="button"
                onClick={() => copyText(ex.id, ex.code, ex.title)}
                className="inline-flex items-center gap-1 cursor-pointer"
                style={{ color: "var(--accent-primary)" }}
              >
                {copiedId === ex.id ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                Salin
              </button>
            </div>
            <pre
              className="p-3 rounded-lg border font-mono text-xs overflow-x-auto"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              {ex.code}
            </pre>
          </div>
        ))}
      </div>

      <ConfirmModal
        open={Boolean(revokeTarget)}
        title={`Cabut API Key "${revokeTarget?.name ?? ""}"?`}
        description="Aplikasi yang masih menggunakan key ini akan langsung mendapat HTTP 401 Unauthorized."
        confirmLabel="Cabut Key"
        busy={busy}
        onCancel={() => setRevokeTarget(null)}
        onConfirm={() => void confirmRevoke()}
      />

      <ConfirmModal
        open={disableOpen}
        title={`Nonaktifkan Mini-BaaS untuk ${target.db_name}?`}
        description="Seluruh API Key dan endpoint Auto-REST project ini akan dihapus. Data tabel database PostgreSQL Anda tetap aman."
        confirmLabel="Nonaktifkan Mini-BaaS"
        busy={busy}
        onCancel={() => setDisableOpen(false)}
        onConfirm={() => void confirmDisable()}
      />
    </div>
  );
}
