import { FileText, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type AuditItem } from "../api";
import { EmptyState, ErrorState, SkeletonCard, StatusBadge } from "../components/UiPrimitives";

export function AuditPage() {
  const [items, setItems] = useState<AuditItem[]>([]);
  const [nextBefore, setNextBefore] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");

  const loadInitial = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.auditList(null, 25);
      setItems(res.items);
      setNextBefore(res.next_before);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat audit log");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadInitial();
  }, [loadInitial]);

  async function loadMore() {
    if (nextBefore == null || loadingMore) return;
    setLoadingMore(true);
    try {
      const res = await api.auditList(nextBefore, 25);
      setItems((prev) => [...prev, ...res.items]);
      setNextBefore(res.next_before);
    } finally {
      setLoadingMore(false);
    }
  }

  if (loading && items.length === 0) {
    return <SkeletonCard rows={6} />;
  }

  if (error && items.length === 0) {
    return <ErrorState message={error} onRetry={loadInitial} />;
  }

  if (items.length === 0) {
    return (
      <EmptyState
        icon={<FileText className="w-6 h-6" />}
        title="Belum ada catatan audit"
        description="Semua aksi sensitif (login, 2FA, perubahan sistem) akan dicatat secara append-only di sini."
      />
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-3">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Menampilkan {items.length} kejadian terbaru (append-only).
        </p>
        <button
          type="button"
          onClick={loadInitial}
          disabled={loading}
          className="min-h-12 md:min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
          Refresh
        </button>
      </div>

      <div
        className="rounded-xl border overflow-x-auto"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <table className="w-full text-left text-sm">
          <thead>
            <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
              <th className="px-4 py-3 font-medium">ID</th>
              <th className="px-4 py-3 font-medium">Waktu (UTC)</th>
              <th className="px-4 py-3 font-medium">Aksi</th>
              <th className="px-4 py-3 font-medium">Status</th>
            </tr>
          </thead>
          <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {items.map((row) => (
              <tr key={row.id}>
                <td className="px-4 py-3 font-mono text-xs">#{row.id}</td>
                <td className="px-4 py-3 text-xs whitespace-nowrap" style={{ color: "var(--text-secondary)" }}>
                  {new Date(row.occurred_at).toISOString().replace("T", " ").slice(0, 19)}
                </td>
                <td className="px-4 py-3 font-mono text-xs">{row.action}</td>
                <td className="px-4 py-3">
                  <StatusBadge
                    label={row.outcome}
                    tone={row.outcome === "success" ? "ok" : "warn"}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {nextBefore != null && items.length >= 25 && (
        <div className="flex justify-center">
          <button
            type="button"
            onClick={loadMore}
            disabled={loadingMore}
            className="min-h-12 px-5 rounded-lg border text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          >
            {loadingMore ? "Memuat..." : "Muat Lebih Lama"}
          </button>
        </div>
      )}
    </div>
  );
}
