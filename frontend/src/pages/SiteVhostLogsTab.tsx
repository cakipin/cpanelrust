import { Download, FileText, RefreshCw, RotateCcw, Save, Search, Zap } from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { api } from "../api";
import {
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

export function SiteVhostTab({
  siteId,
  domain,
  onToast,
}: {
  siteId: string;
  domain: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [original, setOriginal] = useState("");
  const [draft, setDraft] = useState("");
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");
  const [saveError, setSaveError] = useState("");
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError("");
    setSaveError("");
    try {
      const res = await api.siteVhost(siteId);
      setOriginal(res.vhost);
      setDraft(res.vhost);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : "Gagal memuat konfigurasi vhost");
    } finally {
      setLoading(false);
    }
  }, [siteId]);

  useEffect(() => {
    void load();
  }, [load]);

  const http3Enabled = /\bhttp3\s+on\s*;/i.test(draft) || /\blisten\s+[^\n]*\bquic\b/i.test(draft);

  function handleToggleHttp3() {
    if (http3Enabled) {
      setDraft((prev) => prev.replace(/^\s*http3\s+on\s*;\s*\n?/gim, ""));
      return;
    }
    setDraft((prev) => {
      if (prev.includes("server {")) {
        return prev.replace("server {", "server {\n  http3 on;");
      }
      return `${prev}\nhttp3 on;\n`;
    });
  }

  const handleSave = useCallback(
    async (e?: FormEvent) => {
      e?.preventDefault();
      setSaving(true);
      setSaveError("");
      try {
        await api.siteUpdateVhost(siteId, draft);
        setOriginal(draft);
        onToast("success", `Vhost ${domain} divalidasi dan disimpan.`);
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Validasi vhost gagal";
        setSaveError(msg);
        onToast("error", msg);
      } finally {
        setSaving(false);
      }
    },
    [siteId, domain, draft, onToast],
  );

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (!saving && draft !== original) void handleSave();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [saving, draft, original, handleSave]);

  if (loading) return <SkeletonCard rows={5} />;
  if (loadError) return <ErrorState message={loadError} onRetry={load} />;

  return (
    <form
      onSubmit={(e) => void handleSave(e)}
      className="rounded-xl border p-5 space-y-4"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2.5">
          <h2 className="text-base font-semibold">Konfigurasi Nginx Vhost — {domain}</h2>
          <StatusBadge
            tone={http3Enabled ? "ok" : "neutral"}
            label={http3Enabled ? "HTTP/3 ON" : "HTTP/3 OFF"}
          />
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleToggleHttp3}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <Zap className="w-3.5 h-3.5" style={{ color: "var(--accent-primary)" }} />
            {http3Enabled ? "Nonaktifkan HTTP/3" : "Aktifkan HTTP/3"}
          </button>
          <button
            type="button"
            disabled={saving || draft === original}
            onClick={() => {
              setDraft(original);
              setSaveError("");
            }}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
          >
            <RotateCcw className="w-3.5 h-3.5" /> Reset
          </button>
          <button
            type="submit"
            disabled={saving || !draft.trim()}
            className="h-9 px-4 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Save className="w-3.5 h-3.5" />
            {saving ? "Memvalidasi..." : "Save & Validate"}
          </button>
        </div>
      </div>

      {saveError && (
        <div
          className="p-3 rounded-lg border text-xs font-mono"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          <strong>Rollback Otomatis Aktif (REL-09):</strong> {saveError}
        </div>
      )}

      <textarea
        rows={18}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        spellCheck={false}
        placeholder="# Konfigurasi Nginx Vhost..."
        className="w-full p-4 rounded-lg border font-mono text-xs leading-relaxed focus-visible:outline-none"
        style={{
          background: "var(--bg-canvas)",
          borderColor: "var(--border-strong)",
          color: "var(--text-primary)",
        }}
      />

      <p className="text-xs" style={{ color: "var(--text-muted)" }}>
        Setiap penyimpanan menjalankan validasi sintaks Nginx (`nginx -t` / balanced braces) dan otomatis me-rollback bila konfigurasi tidak valid.
      </p>
    </form>
  );
}

type LogType = "nginx_access" | "nginx_error" | "php_fpm_error";

const LOG_TABS: Array<{ id: LogType; label: string }> = [
  { id: "nginx_error", label: "Nginx Error Log" },
  { id: "nginx_access", label: "Nginx Access Log" },
  { id: "php_fpm_error", label: "PHP-FPM Error Log" },
];

export function SiteLogsTab({
  siteId,
  domain,
}: {
  siteId: string;
  domain: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [logType, setLogType] = useState<LogType>("nginx_error");
  const [lines, setLines] = useState(200);
  const [filter, setFilter] = useState("");
  const [logPath, setLogPath] = useState("");
  const [content, setContent] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const res = await api.siteLogs(siteId, logType, lines);
      setLogPath(res.log_path);
      setContent(res.content);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat log");
    } finally {
      setLoading(false);
    }
  }, [siteId, logType, lines]);

  useEffect(() => {
    void load();
  }, [load]);

  const filteredContent = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return content;
    return content
      .split("\n")
      .filter((line) => line.toLowerCase().includes(q))
      .join("\n");
  }, [content, filter]);

  function handleDownload() {
    const blob = new Blob([filteredContent], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${domain}-${logType}.log`;
    a.click();
    URL.revokeObjectURL(url);
  }

  return (
    <div
      className="rounded-xl border p-5 space-y-4"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          {LOG_TABS.map((t) => {
            const active = logType === t.id;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setLogType(t.id)}
                className="h-9 px-3 rounded-lg border text-xs font-medium cursor-pointer"
                style={{
                  background: active ? "var(--accent-primary)" : "var(--bg-canvas)",
                  borderColor: active ? "var(--accent-primary)" : "var(--border-strong)",
                  color: active ? "var(--bg-surface)" : "var(--text-primary)",
                }}
              >
                {t.label}
              </button>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search
              className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2"
              style={{ color: "var(--text-muted)" }}
            />
            <input
              type="text"
              placeholder="Filter log..."
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              className="h-9 pl-8 pr-3 w-44 rounded-lg border text-xs"
              style={{
                background: "var(--bg-canvas)",
                borderColor: "var(--border-strong)",
                color: "var(--text-primary)",
              }}
            />
          </div>
          <select
            value={lines}
            onChange={(e) => setLines(Number(e.target.value))}
            aria-label="Jumlah baris log"
            className="h-9 px-2.5 rounded-lg border text-xs"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          >
            {[100, 200, 500].map((n) => (
              <option key={n} value={n}>
                {n} baris
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => void load()}
            aria-label="Refresh log"
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Refresh
          </button>
          <button
            type="button"
            disabled={!filteredContent}
            onClick={handleDownload}
            className="h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer disabled:opacity-50"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <Download className="w-3.5 h-3.5" /> Download
          </button>
        </div>
      </div>

      {logPath && (
        <div className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
          Sumber: {logPath}
        </div>
      )}

      {loading ? (
        <SkeletonCard rows={5} />
      ) : error ? (
        <ErrorState message={error} onRetry={() => void load()} />
      ) : !filteredContent.trim() ? (
        <EmptyState
          icon={<FileText className="w-6 h-6" />}
          title="Belum ada entri log"
          description="Log akan muncul di sini saat Nginx atau PHP-FPM menulis aktivitas untuk domain ini."
        />
      ) : (
        <pre
          className="p-4 rounded-lg border overflow-auto max-h-[460px] font-mono text-xs leading-relaxed whitespace-pre-wrap"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          {filteredContent}
        </pre>
      )}
    </div>
  );
}
