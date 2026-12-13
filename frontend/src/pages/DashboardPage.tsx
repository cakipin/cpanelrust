import { Cpu, HardDrive, ListChecks, MemoryStick, RefreshCw, Server } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type JobItem, type SystemStats } from "../api";
import { ResourceChart, type ResourceSample } from "../components/ResourceChart";
import {
  SecurityOverviewCard,
  type SecurityOverviewData,
} from "../components/SecurityOverviewCard";
import { EmptyState, ErrorState, SkeletonCard, StatusBadge } from "../components/UiPrimitives";

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / 1024 ** idx).toFixed(1)} ${units[idx]}`;
}

function formatUptime(secs: number): string {
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d > 0) return `${d}h ${h}j ${m}m`;
  return `${h}j ${m}m`;
}

export function DashboardPage({ onOpenSecurity }: { onOpenSecurity?: () => void }) {
  const [stats, setStats] = useState<SystemStats | null>(null);
  const [jobs, setJobs] = useState<JobItem[]>([]);
  const [history, setHistory] = useState<ResourceSample[]>([]);
  const [historyError, setHistoryError] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [bottomTab, setBottomTab] = useState<"storage" | "jobs">("storage");
  const [secData, setSecData] = useState<SecurityOverviewData | null>(null);
  const [secLoading, setSecLoading] = useState(true);
  const [secError, setSecError] = useState("");

  const loadSecurity = useCallback(async () => {
    setSecLoading(true);
    setSecError("");
    const [wafRes, auditRes, cfRes] = await Promise.allSettled([
      api.securityWafGet(),
      api.aiAuditRunsList(),
      api.cloudflareConfigGet(),
    ]);
    if (
      wafRes.status === "rejected" &&
      auditRes.status === "rejected" &&
      cfRes.status === "rejected"
    ) {
      setSecError("Gagal memuat ringkasan keamanan");
    } else {
      setSecData({
        waf: wafRes.status === "fulfilled" ? wafRes.value.config : null,
        bannedCount: wafRes.status === "fulfilled" ? wafRes.value.banned_ips.length : 0,
        latestAudit:
          auditRes.status === "fulfilled" && auditRes.value.items.length > 0
            ? auditRes.value.items[0]
            : null,
        cloudflareConfigured: cfRes.status === "fulfilled" ? cfRes.value.configured : false,
        cloudflareZoneName: cfRes.status === "fulfilled" ? cfRes.value.zone_name : "",
      });
    }
    setSecLoading(false);
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    setHistoryError("");
    try {
      const [statsRes, jobsRes, histRes] = await Promise.all([
        api.systemStats(),
        api.jobsList(10),
        api.systemStatsHistory(60).catch((err) => {
          setHistoryError(err instanceof Error ? err.message : "Gagal memuat histori resource");
          return { items: [] as ResourceSample[] };
        }),
      ]);
      setStats(statsRes);
      setJobs(jobsRes.items);
      if (histRes.items.length > 0) {
        setHistory(histRes.items);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat telemetri host");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => {
      void load();
    }, 10000);
    return () => window.clearInterval(timer);
  }, [load]);

  useEffect(() => {
    void loadSecurity();
  }, [loadSecurity]);

  if (loading && !stats) {
    return (
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <SkeletonCard rows={3} />
        <SkeletonCard rows={3} />
        <SkeletonCard rows={3} />
      </div>
    );
  }

  if (error && !stats) {
    return <ErrorState message={error} onRetry={load} />;
  }

  if (!stats) return null;

  const memPct = stats.mem_total > 0 ? Math.round((stats.mem_used / stats.mem_total) * 100) : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Host: <strong style={{ color: "var(--text-primary)" }}>{stats.hostname ?? "localhost"}</strong>
            {" · "}
            {stats.os ?? "OS"}
            {" · "}
            Uptime {formatUptime(stats.uptime_secs)}
          </p>
        </div>
        <button
          type="button"
          onClick={() => {
            void load();
            void loadSecurity();
          }}
          disabled={loading}
          className="min-h-12 md:min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer disabled:opacity-60"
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

      {/* Ringkasan Metrik Host */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div
          className="rounded-xl border p-5 space-y-2"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
              CPU Usage
            </span>
            <Cpu className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          </div>
          <p className="text-2xl font-semibold">{stats.cpu_percent.toFixed(1)}%</p>
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>
            {stats.cpu_count} core · Load {stats.load.map((l) => l.toFixed(2)).join(" / ")}
          </p>
        </div>

        <div
          className="rounded-xl border p-5 space-y-2"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
              Memori (RAM)
            </span>
            <MemoryStick className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          </div>
          <p className="text-2xl font-semibold">{memPct}%</p>
          <p className="text-xs" style={{ color: "var(--text-muted)" }}>
            {formatBytes(stats.mem_used)} / {formatBytes(stats.mem_total)}
          </p>
        </div>

        <div
          className="rounded-xl border p-5 space-y-2"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium" style={{ color: "var(--text-secondary)" }}>
              Status Layanan
            </span>
            <Server className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
          </div>
          <div className="flex flex-wrap gap-2 pt-1">
            <StatusBadge label="panel-api: Aktif" tone="ok" />
            <StatusBadge label="PostgreSQL: Aktif" tone="ok" />
            <StatusBadge
              label={
                stats.agent_connected
                  ? `agentd: Aktif (v${stats.agent_version ?? "0.1.0"})`
                  : "agentd: Terputus"
              }
              tone={stats.agent_connected ? "ok" : "warn"}
            />
          </div>
        </div>
      </div>

      <SecurityOverviewCard
        data={secData}
        agentConnected={Boolean(stats.agent_connected)}
        loading={secLoading}
        error={secError}
        onRetry={loadSecurity}
        onOpenSecurity={onOpenSecurity}
      />

      <ResourceChart samples={history} loading={loading} error={historyError} onRetry={load} />

      {/* Host Storage & Recent Job Queue (Tabbed) */}
      <div
        className="rounded-xl border overflow-hidden"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div
          className="px-4 py-3 border-b flex flex-wrap items-center gap-2"
          style={{ borderColor: "var(--border-subtle)" }}
          role="tablist"
        >
          <button
            type="button"
            role="tab"
            aria-selected={bottomTab === "storage"}
            onClick={() => setBottomTab("storage")}
            className="min-h-9 px-3.5 rounded-lg border inline-flex items-center gap-2 text-xs font-medium cursor-pointer active:scale-[0.98]"
            style={
              bottomTab === "storage"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-canvas)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <HardDrive className="w-3.5 h-3.5" />
            Host Storage ({stats.disks.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={bottomTab === "jobs"}
            onClick={() => setBottomTab("jobs")}
            className="min-h-9 px-3.5 rounded-lg border inline-flex items-center gap-2 text-xs font-medium cursor-pointer active:scale-[0.98]"
            style={
              bottomTab === "jobs"
                ? {
                    background: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--bg-surface)",
                  }
                : {
                    background: "var(--bg-canvas)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }
            }
          >
            <ListChecks className="w-3.5 h-3.5" />
            Recent Job Queue ({jobs.length})
          </button>
        </div>

        {bottomTab === "storage" ? (
          stats.disks.length === 0 ? (
            <div className="p-4">
              <EmptyState
                icon={<HardDrive className="w-5 h-5" />}
                title="No storage devices found"
                description="Host mount points and disk usage will appear here."
              />
            </div>
          ) : (
            <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
              {stats.disks.map((d) => {
                const used = Math.max(0, d.total - d.available);
                const pct = d.total > 0 ? Math.round((used / d.total) * 100) : 0;
                return (
                  <div key={d.mount} className="px-5 py-3.5 flex items-center justify-between gap-4 text-sm">
                    <span className="font-mono truncate">{d.mount}</span>
                    <span className="shrink-0" style={{ color: "var(--text-secondary)" }}>
                      {formatBytes(used)} / {formatBytes(d.total)} ({pct}%)
                    </span>
                  </div>
                );
              })}
            </div>
          )
        ) : jobs.length === 0 ? (
          <div className="p-4">
            <EmptyState
              icon={<ListChecks className="w-5 h-5" />}
              title="No jobs yet"
              description="Asynchronous tasks (site provisioning, SSL, backups) will be tracked here."
            />
          </div>
        ) : (
          <div className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {jobs.map((j) => (
              <div key={j.id} className="px-5 py-3 flex items-center justify-between gap-4 text-sm">
                <div className="min-w-0">
                  <p className="font-mono text-xs truncate">{j.operation_type}</p>
                  <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
                    {j.resource_type}:{j.resource_id} · attempt {j.attempt_count}
                  </p>
                </div>
                <StatusBadge
                  label={j.status}
                  tone={j.status === "succeeded" ? "ok" : "warn"}
                />
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
