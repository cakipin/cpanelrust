import { PackageCheck, Play, RefreshCw, RotateCw, Square, Terminal } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type SiteRuntimeStatus } from "../api";
import { StatusBadge, type ToastKind } from "./UiPrimitives";

type RuntimeAction = "start" | "restart" | "stop" | "install_deps";

export function SiteRuntimeControlCard({
  siteId,
  domain,
  onToast,
}: {
  siteId: string;
  domain: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [status, setStatus] = useState<SiteRuntimeStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<RuntimeAction | null>(null);
  const [confirmAction, setConfirmAction] = useState<RuntimeAction | null>(null);
  const [lastOutput, setLastOutput] = useState<{ action: string; output: string; message: string } | null>(null);

  const loadStatus = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.siteRuntimeStatus(siteId);
      setStatus(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Gagal memuat status runtime Node.js");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  async function runAction(action: RuntimeAction) {
    setConfirmAction(null);
    setBusyAction(action);
    try {
      const res = await api.siteRuntimeAction(siteId, action);
      setLastOutput({ action: res.action, output: res.output, message: res.message });
      setStatus((prev) => (prev ? { ...prev, active_state: res.active_state } : prev));
      onToast("success", res.message || `Aksi ${action} selesai`);
    } catch (e) {
      const msg = e instanceof Error ? e.message : `Aksi ${action} gagal`;
      onToast("error", msg);
    } finally {
      setBusyAction(null);
    }
  }

  const isActive = status?.active_state === "active";

  return (
    <section
      className="rounded-xl border p-4 space-y-3"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      aria-label="Kontrol Runtime Node.js"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0 space-y-0.5">
          <div className="flex flex-wrap items-center gap-2">
            <Terminal className="w-4 h-4 shrink-0" style={{ color: "var(--accent-primary)" }} />
            <h2 className="text-sm font-semibold">Kontrol Runtime Node.js</h2>
            {status && (
              <StatusBadge
                label={status.active_state}
                tone={isActive ? "ok" : "warn"}
              />
            )}
          </div>
          <p className="text-xs break-words" style={{ color: "var(--text-secondary)" }}>
            Dijalankan aman via <span className="font-mono">agentd</span> (user <span className="font-mono">www-data</span>) tanpa membuka shell SSH ke user SFTP site.
          </p>
        </div>

        <button
          type="button"
          onClick={() => void loadStatus()}
          disabled={loading || busyAction !== null}
          aria-label="Refresh status runtime"
          className="min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-60 active:scale-[0.98] focus-visible:ring-2"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-primary)",
          }}
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          Refresh
        </button>
      </div>

      {loading && !status && (
        <div
          className="rounded-lg border p-3 text-xs"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
        >
          Memuat status service Node.js...
        </div>
      )}

      {!loading && error && (
        <div
          className="rounded-lg border p-3 flex flex-wrap items-center justify-between gap-2 text-xs"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
        >
          <span>{error}</span>
          <button
            type="button"
            onClick={() => void loadStatus()}
            className="min-h-9 px-3 rounded-lg border text-xs font-medium cursor-pointer active:scale-[0.98]"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            Coba Lagi
          </button>
        </div>
      )}

      {status && (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs" style={{ color: "var(--text-secondary)" }}>
            <span>
              Service: <span className="font-mono">{status.service_name}</span>
            </span>
            {status.proxy_port > 0 && (
              <span>
                Port: <span className="font-mono">127.0.0.1:{status.proxy_port}</span>
              </span>
            )}
            <span>
              package.json:{" "}
              <span className="font-medium" style={{ color: "var(--text-primary)" }}>
                {status.has_package_json ? "Tersedia" : "Tidak ada"}
              </span>
            </span>
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={busyAction !== null || isActive}
              onClick={() => void runAction("start")}
              className="min-h-10 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50 active:scale-[0.98] focus-visible:ring-2"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <Play className="w-3.5 h-3.5" />
              {busyAction === "start" ? "Menyalakan..." : "Start"}
            </button>

            <button
              type="button"
              disabled={busyAction !== null}
              onClick={() => void runAction("restart")}
              className="min-h-10 px-3.5 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50 active:scale-[0.98] focus-visible:ring-2"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <RotateCw className={`w-3.5 h-3.5 ${busyAction === "restart" ? "animate-spin" : ""}`} />
              {busyAction === "restart" ? "Merestart..." : "Restart"}
            </button>

            <button
              type="button"
              disabled={busyAction !== null || !isActive}
              onClick={() => setConfirmAction("stop")}
              className="min-h-10 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50 active:scale-[0.98] focus-visible:ring-2"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              <Square className="w-3.5 h-3.5" />
              {busyAction === "stop" ? "Menghentikan..." : "Stop"}
            </button>

            <button
              type="button"
              disabled={busyAction !== null || !status.has_package_json}
              onClick={() => setConfirmAction("install_deps")}
              title={
                status.has_package_json
                  ? "Jalankan npm install --omit=dev --ignore-scripts"
                  : "File package.json belum ada di folder public"
              }
              className="min-h-10 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50 active:scale-[0.98] focus-visible:ring-2"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-strong)",
                color: "var(--text-primary)",
              }}
            >
              <PackageCheck className="w-3.5 h-3.5" />
              {busyAction === "install_deps" ? "Menginstal..." : "npm install (Aman)"}
            </button>
          </div>

          {lastOutput && (
            <div
              className="rounded-lg border p-3 space-y-1.5"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center justify-between gap-2 text-xs">
                <span className="font-medium" style={{ color: "var(--text-primary)" }}>
                  Log Aksi: <span className="font-mono">{lastOutput.action}</span>
                </span>
                <button
                  type="button"
                  onClick={() => setLastOutput(null)}
                  className="text-xs cursor-pointer hover:underline"
                  style={{ color: "var(--text-muted)" }}
                >
                  Tutup
                </button>
              </div>
              <pre
                className="text-[11px] font-mono whitespace-pre-wrap break-words max-h-48 overflow-y-auto"
                style={{ color: "var(--text-secondary)" }}
              >
                {lastOutput.output || lastOutput.message}
              </pre>
            </div>
          )}
        </div>
      )}

      {confirmAction && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          style={{ background: "rgba(9, 13, 22, 0.65)" }}
          role="dialog"
          aria-modal="true"
          aria-labelledby="rt-confirm-title"
        >
          <div
            className="w-full max-w-md rounded-xl border p-5 space-y-4"
            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
          >
            <div className="space-y-1">
              <h3 id="rt-confirm-title" className="text-sm font-semibold">
                {confirmAction === "stop"
                  ? `Hentikan service ${domain}?`
                  : `Jalankan npm install aman untuk ${domain}?`}
              </h3>
              <p className="text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                {confirmAction === "stop"
                  ? "Aplikasi Node.js akan berhenti sementara hingga dinyalakan kembali."
                  : "Perintah npm install --omit=dev --ignore-scripts --no-audit --no-fund dijalankan sebagai user www-data (timeout 90 detik) tanpa script postinstall."}
              </p>
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmAction(null)}
                className="min-h-10 px-4 rounded-lg border text-xs font-medium cursor-pointer active:scale-[0.98]"
                style={{ borderColor: "var(--border-subtle)", color: "var(--text-primary)" }}
              >
                Batal
              </button>
              <button
                type="button"
                onClick={() => void runAction(confirmAction)}
                className="min-h-10 px-4 rounded-lg text-xs font-medium cursor-pointer active:scale-[0.98]"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                Ya, Lanjutkan
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
