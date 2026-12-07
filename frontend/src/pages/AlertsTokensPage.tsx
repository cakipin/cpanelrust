import { Bell, Copy, KeyRound, Plus, RefreshCw, Send, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type AlertChannelItem, type ApiTokenItem } from "../api";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

const ALL_SCOPES = ["read:sites", "write:sites", "read:backups", "read:audit"] as const;

export function AlertsTokensPage({
  onToast,
}: {
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [tab, setTab] = useState<"alerts" | "tokens">("alerts");
  const [channels, setChannels] = useState<AlertChannelItem[]>([]);
  const [tokens, setTokens] = useState<ApiTokenItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  // Alert channel form
  const [chOpen, setChOpen] = useState(false);
  const [chName, setChName] = useState("");
  const [chType, setChType] = useState<"webhook" | "discord" | "slack" | "telegram">("webhook");
  const [chUrl, setChUrl] = useState("");
  const [delChannel, setDelChannel] = useState<AlertChannelItem | null>(null);

  // PAT form
  const [tkOpen, setTkOpen] = useState(false);
  const [tkName, setTkName] = useState("");
  const [tkScopes, setTkScopes] = useState<string[]>(["read:sites"]);
  const [tkDays, setTkDays] = useState(30);
  const [createdToken, setCreatedToken] = useState<string | null>(null);
  const [delToken, setDelToken] = useState<ApiTokenItem | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [cRes, tRes] = await Promise.all([api.alertChannelsList(), api.apiTokensList()]);
      setChannels(cRes.items);
      setTokens(tRes.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat data Alerts & Tokens");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleCreateChannel(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.alertChannelCreate({
        name: chName.trim(),
        channel_type: chType,
        target_url: chUrl.trim(),
      });
      onToast("success", `Alert channel ${chName} disimpan (terenkripsi & lolos SSRF Guard).`);
      setChName("");
      setChUrl("");
      setChOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat channel");
    } finally {
      setBusy(false);
    }
  }

  async function handleTestChannel(ch: AlertChannelItem) {
    setBusy(true);
    try {
      const res = await api.alertChannelTest(ch.id);
      onToast("success", res.message);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal uji channel");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDeleteChannel() {
    if (!delChannel) return;
    setBusy(true);
    try {
      await api.alertChannelDelete(delChannel.id);
      onToast("info", `Channel ${delChannel.name} dihapus.`);
      setDelChannel(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus channel");
    } finally {
      setBusy(false);
    }
  }

  function toggleScope(sc: string) {
    setTkScopes((prev) =>
      prev.includes(sc) ? prev.filter((s) => s !== sc) : [...prev, sc],
    );
  }

  async function handleCreateToken(e: FormEvent) {
    e.preventDefault();
    if (tkScopes.length === 0) {
      onToast("error", "Pilih minimal satu scope.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.apiTokenCreate({
        name: tkName.trim(),
        scopes: tkScopes,
        expires_days: tkDays,
      });
      setCreatedToken(res.token);
      setTkName("");
      setTkOpen(false);
      onToast("success", "Personal Access Token dibuat. Salin token sekarang — hanya tampil sekali.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat token");
    } finally {
      setBusy(false);
    }
  }

  async function confirmRevokeToken() {
    if (!delToken) return;
    setBusy(true);
    try {
      await api.apiTokenRevoke(delToken.id);
      onToast("info", `Token ${delToken.name} dicabut.`);
      setDelToken(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mencabut token");
    } finally {
      setBusy(false);
    }
  }

  if (loading && channels.length === 0 && tokens.length === 0) return <SkeletonCard rows={5} />;
  if (error && channels.length === 0) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex gap-1">
          {(
            [
              { id: "alerts", label: "Alert Channels (SSRF Guard)" },
              { id: "tokens", label: "Scoped API Tokens (PAT)" },
            ] as const
          ).map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className="px-4 py-2.5 text-sm font-medium border-b-2 -mb-px cursor-pointer"
              style={{
                borderColor: tab === t.id ? "var(--accent-primary)" : "transparent",
                color: tab === t.id ? "var(--accent-primary)" : "var(--text-secondary)",
              }}
            >
              {t.label}
            </button>
          ))}
        </div>
        <button
          type="button"
          onClick={() => void load()}
          className="h-9 px-3 mb-2 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
          style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} /> Refresh
        </button>
      </div>

      {tab === "alerts" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Channel notifikasi HTTPS dengan SSRF Guard (`SEC-T10`: menolak localhost, private IP, &amp; cloud metadata).
            </p>
            <button
              type="button"
              onClick={() => setChOpen((v) => !v)}
              className="h-10 px-4 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Plus className="w-4 h-4" /> Add Channel
            </button>
          </div>

          {chOpen && (
            <form
              onSubmit={(e) => void handleCreateChannel(e)}
              className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 gap-4"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
            >
              <div>
                <label className="block text-xs font-medium mb-1">Nama Channel</label>
                <input
                  type="text"
                  required
                  placeholder="ops-discord"
                  value={chName}
                  onChange={(e) => setChName(e.target.value)}
                  className="w-full h-11 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Tipe</label>
                <select
                  value={chType}
                  onChange={(e) => setChType(e.target.value as "webhook" | "discord" | "slack" | "telegram")}
                  className="w-full h-11 px-3 rounded-lg border text-sm"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <option value="webhook">Webhook HTTPS</option>
                  <option value="discord">Discord Webhook</option>
                  <option value="slack">Slack Webhook</option>
                  <option value="telegram">Telegram Bot API</option>
                </select>
              </div>
              <div className="md:col-span-2">
                <label className="block text-xs font-medium mb-1">Target URL (wajib https:// publik, terenkripsi di DB)</label>
                <input
                  type="url"
                  required
                  placeholder="https://hooks.slack.com/services/..."
                  value={chUrl}
                  onChange={(e) => setChUrl(e.target.value)}
                  className="w-full h-11 px-3 rounded-lg border text-sm font-mono"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
              </div>
              <div className="md:col-span-2 flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setChOpen(false)}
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
                  Simpan Channel
                </button>
              </div>
            </form>
          )}

          {channels.length === 0 ? (
            <EmptyState
              icon={<Bell className="w-6 h-6" />}
              title="Belum ada Alert Channel"
              description="Tambahkan Webhook, Discord, Slack, atau Telegram HTTPS untuk menerima notifikasi server."
            />
          ) : (
            <div
              className="rounded-xl border divide-y"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              {channels.map((ch) => (
                <div key={ch.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-sm">{ch.name}</span>
                    <StatusBadge label={ch.channel_type.toUpperCase()} tone="ok" />
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleTestChannel(ch)}
                      className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                      style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                    >
                      <Send className="w-3.5 h-3.5" /> Test Alert
                    </button>
                    <button
                      type="button"
                      onClick={() => setDelChannel(ch)}
                      className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                      style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                    >
                      <Trash2 className="w-3.5 h-3.5" /> Hapus
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "tokens" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              Token API ber-scope dengan masa kedaluwarsa wajib (hanya SHA-256 hash yang disimpan di server).
            </p>
            <button
              type="button"
              onClick={() => setTkOpen((v) => !v)}
              className="h-10 px-4 rounded-lg inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Plus className="w-4 h-4" /> Create Token
            </button>
          </div>

          {createdToken && (
            <div
              className="rounded-xl border p-4 space-y-2"
              style={{ background: "var(--bg-surface)", borderColor: "var(--accent-primary)" }}
            >
              <p className="text-xs font-semibold">Salin Token Sekarang (hanya ditampilkan sekali):</p>
              <div className="flex items-center gap-2">
                <code
                  className="flex-1 p-2.5 rounded-lg border font-mono text-xs break-all"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
                >
                  {createdToken}
                </code>
                <button
                  type="button"
                  onClick={() => {
                    void navigator.clipboard.writeText(createdToken);
                    onToast("success", "Token disalin ke clipboard.");
                  }}
                  className="h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <Copy className="w-3.5 h-3.5" /> Copy
                </button>
              </div>
            </div>
          )}

          {tkOpen && (
            <form
              onSubmit={(e) => void handleCreateToken(e)}
              className="rounded-xl border p-5 space-y-4"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
            >
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-medium mb-1">Nama Token</label>
                  <input
                    type="text"
                    required
                    placeholder="ci-deploy-bot"
                    value={tkName}
                    onChange={(e) => setTkName(e.target.value)}
                    className="w-full h-11 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                </div>
                <div>
                  <label className="block text-xs font-medium mb-1">Masa Berlaku (1–365 hari)</label>
                  <input
                    type="number"
                    min={1}
                    max={365}
                    value={tkDays}
                    onChange={(e) => setTkDays(Number(e.target.value))}
                    className="w-full h-11 px-3 rounded-lg border text-sm"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  />
                </div>
              </div>
              <div className="space-y-2">
                <label className="block text-xs font-medium">Scopes Diizinkan</label>
                <div className="flex flex-wrap gap-3 text-xs">
                  {ALL_SCOPES.map((sc) => (
                    <label key={sc} className="inline-flex items-center gap-1.5 cursor-pointer font-mono">
                      <input
                        type="checkbox"
                        checked={tkScopes.includes(sc)}
                        onChange={() => toggleScope(sc)}
                      />
                      <span>{sc}</span>
                    </label>
                  ))}
                </div>
              </div>
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setTkOpen(false)}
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
                  Generate Token
                </button>
              </div>
            </form>
          )}

          {tokens.length === 0 ? (
            <EmptyState
              icon={<KeyRound className="w-6 h-6" />}
              title="Belum ada API Token"
              description="Buat Scoped Personal Access Token untuk integrasi CI/CD atau skrip otomasi."
            />
          ) : (
            <div
              className="rounded-xl border divide-y"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              {tokens.map((t) => (
                <div key={t.id} className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                  <div className="space-y-1">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-sm">{t.name}</span>
                      <span className="font-mono text-xs" style={{ color: "var(--text-muted)" }}>
                        {t.token_prefix}…
                      </span>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      {t.scopes.map((sc) => (
                        <StatusBadge key={sc} label={sc} />
                      ))}
                      <span className="text-xs" style={{ color: "var(--text-muted)" }}>
                        Exp: {new Date(t.expires_at).toLocaleDateString("id-ID")}
                      </span>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => setDelToken(t)}
                    className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                  >
                    <Trash2 className="w-3.5 h-3.5" /> Revoke
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      <ConfirmModal
        open={delChannel != null}
        title={`Hapus alert channel ${delChannel?.name ?? ""}?`}
        description="Channel dan URL terenkripsinya akan dihapus permanen."
        confirmLabel="Hapus Channel"
        busy={busy}
        onCancel={() => setDelChannel(null)}
        onConfirm={confirmDeleteChannel}
      />

      <ConfirmModal
        open={delToken != null}
        title={`Cabut token ${delToken?.name ?? ""}?`}
        description="Integrasi yang menggunakan token ini akan langsung kehilangan akses."
        confirmLabel="Revoke Token"
        busy={busy}
        onCancel={() => setDelToken(null)}
        onConfirm={confirmRevokeToken}
      />
    </div>
  );
}
