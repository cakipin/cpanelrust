import { Clock, Plus, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, type CronJobItem } from "../api";
import {
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export { SiteFilesTab } from "./SiteFileManager";

export function SiteCronTab({
  siteId,
  onToast,
}: {
  siteId: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [items, setItems] = useState<CronJobItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [schedule, setSchedule] = useState("*/5 * * * *");
  const [command, setCommand] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.cronsList(siteId);
      setItems(res.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat cron jobs");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleAdd(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await api.createCron(siteId, schedule.trim(), command.trim());
      setCommand("");
      onToast("success", "Cron job disinkronkan sebagai UID tenant.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menambah cron");
    } finally {
      setBusy(false);
    }
  }

  async function handleDelete(cronId: string) {
    try {
      await api.deleteCron(siteId, cronId);
      onToast("info", "Cron job dihapus.");
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus cron");
    }
  }

  if (loading && items.length === 0) return <SkeletonCard rows={3} />;
  if (error) return <ErrorState message={error} onRetry={load} />;

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleAdd}
        className="rounded-xl border p-4 grid grid-cols-1 md:grid-cols-4 gap-3 items-end"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div>
          <label className="block text-xs font-medium mb-1">Schedule (5 field)</label>
          <input
            type="text"
            required
            value={schedule}
            onChange={(e) => setSchedule(e.target.value)}
            className="w-full h-12 px-3 rounded-lg border font-mono text-sm"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <div className="md:col-span-2">
          <label className="block text-xs font-medium mb-1">Command (jalan sebagai UID tenant)</label>
          <input
            type="text"
            required
            placeholder="php /var/www/tenant/app/artisan schedule:run"
            value={command}
            onChange={(e) => setCommand(e.target.value)}
            className="w-full h-12 px-3 rounded-lg border font-mono text-sm"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          />
        </div>
        <button
          type="submit"
          disabled={busy}
          className="min-h-12 px-4 rounded-lg inline-flex items-center justify-center gap-2 text-sm font-medium cursor-pointer"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Plus className="w-4 h-4" /> Tambah Cron
        </button>
      </form>

      {items.length === 0 ? (
        <EmptyState
          icon={<Clock className="w-6 h-6" />}
          title="Belum ada Cron Job"
          description="Jadwal dijalankan oleh sistem dengan privilege UID tenant."
        />
      ) : (
        <div
          className="rounded-xl border divide-y"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          {items.map((c) => (
            <div key={c.id} className="px-4 py-3 flex items-center justify-between gap-3 text-sm">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <code className="font-mono text-xs font-semibold">{c.schedule}</code>
                  <StatusBadge label={c.enabled ? "Aktif" : "Nonaktif"} tone="ok" />
                </div>
                <p className="font-mono text-xs truncate mt-1" style={{ color: "var(--text-secondary)" }}>
                  {c.command}
                </p>
              </div>
              <button
                type="button"
                onClick={() => void handleDelete(c.id)}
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
  );
}
