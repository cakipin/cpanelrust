import { AlertTriangle, CheckCircle2, Info, RefreshCw, X } from "lucide-react";
import type { ReactNode } from "react";

export type ToastKind = "success" | "error" | "info";

export interface ToastItem {
  id: number;
  kind: ToastKind;
  message: string;
}

export function ToastContainer({
  toasts,
  onDismiss,
}: {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}) {
  if (toasts.length === 0) return null;
  return (
    <div
      className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm w-[calc(100vw-2rem)]"
      style={{ paddingBottom: "env(safe-area-inset-bottom)" }}
      role="status"
      aria-live="polite"
    >
      {toasts.map((t) => (
        <div
          key={t.id}
          className="flex items-center gap-3 px-4 py-3 rounded-lg border shadow-lg text-sm"
          style={{
            background: "var(--bg-surface-elevated)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          {t.kind === "success" && (
            <CheckCircle2 className="w-4 h-4 shrink-0" style={{ color: "var(--accent-primary)" }} />
          )}
          {t.kind === "error" && (
            <AlertTriangle className="w-4 h-4 shrink-0" style={{ color: "var(--accent-primary)" }} />
          )}
          {t.kind === "info" && (
            <Info className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
          )}
          <span className="flex-1 truncate">{t.message}</span>
          <button
            type="button"
            onClick={() => onDismiss(t.id)}
            aria-label="Tutup notifikasi"
            className="p-1.5 rounded hover:opacity-80 focus-visible:ring-2 cursor-pointer"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      ))}
    </div>
  );
}

export function ConfirmModal({
  open,
  title,
  description,
  confirmLabel = "Konfirmasi",
  cancelLabel = "Batal",
  busy = false,
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  busy?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  if (!open) return null;
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ background: "rgba(9, 13, 22, 0.55)" }}
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-modal-title"
    >
      <div
        className="w-full max-w-md rounded-xl border p-6 shadow-xl"
        style={{
          background: "var(--bg-surface-elevated)",
          borderColor: "var(--border-strong)",
          color: "var(--text-primary)",
        }}
      >
        <h2 id="confirm-modal-title" className="text-base font-semibold">
          {title}
        </h2>
        <p className="mt-2 text-sm" style={{ color: "var(--text-secondary)" }}>
          {description}
        </p>
        <div className="mt-6 flex items-center justify-end gap-3">
          <button
            type="button"
            disabled={busy}
            onClick={onCancel}
            className="min-h-12 px-4 rounded-lg border text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          >
            {cancelLabel}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={onConfirm}
            className="min-h-12 px-4 rounded-lg text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer disabled:opacity-60"
            style={{
              background: "var(--accent-primary)",
              color: "var(--bg-surface)",
            }}
          >
            {busy ? "Memproses..." : confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

export function SkeletonCard({ rows = 3 }: { rows?: number }) {
  return (
    <div
      className="rounded-xl border p-5 animate-pulse space-y-3"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="h-4 w-1/3 rounded" style={{ background: "var(--border-subtle)" }} />
      {Array.from({ length: rows }).map((_, i) => (
        <div key={i} className="h-3 w-full rounded" style={{ background: "var(--border-subtle)" }} />
      ))}
    </div>
  );
}

export function ErrorState({
  title = "Gagal memuat data",
  message,
  onRetry,
}: {
  title?: string;
  message: string;
  onRetry: () => void;
}) {
  return (
    <div
      className="rounded-xl border p-6 text-center space-y-3"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
    >
      <AlertTriangle className="w-8 h-8 mx-auto" style={{ color: "var(--accent-primary)" }} />
      <h3 className="text-base font-semibold" style={{ color: "var(--text-primary)" }}>
        {title}
      </h3>
      <p className="text-sm max-w-md mx-auto" style={{ color: "var(--text-secondary)" }}>
        {message}
      </p>
      <button
        type="button"
        onClick={onRetry}
        className="inline-flex items-center gap-2 min-h-12 px-5 rounded-lg text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
        style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
      >
        <RefreshCw className="w-4 h-4" />
        Coba Lagi
      </button>
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  action?: ReactNode;
}) {
  return (
    <div
      className="rounded-xl border p-8 text-center space-y-3"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="mx-auto w-12 h-12 rounded-xl flex items-center justify-center border"
        style={{ borderColor: "var(--border-subtle)", color: "var(--accent-primary)" }}
      >
        {icon}
      </div>
      <h3 className="text-base font-semibold" style={{ color: "var(--text-primary)" }}>
        {title}
      </h3>
      <p className="text-sm max-w-md mx-auto" style={{ color: "var(--text-secondary)" }}>
        {description}
      </p>
      {action && <div className="pt-2">{action}</div>}
    </div>
  );
}

export function StatusBadge({ label, tone = "neutral" }: { label: string; tone?: "ok" | "warn" | "neutral" }) {
  const borderColor = tone === "ok" ? "var(--accent-primary)" : "var(--border-strong)";
  const textColor = tone === "ok" ? "var(--accent-primary)" : "var(--text-secondary)";
  return (
    <span
      className="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-medium border"
      style={{ borderColor, color: textColor, background: "var(--bg-canvas)" }}
    >
      {label}
    </span>
  );
}
