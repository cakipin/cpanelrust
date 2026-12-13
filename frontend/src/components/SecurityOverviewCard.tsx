import {
  ArrowUpRight,
  Ban,
  Cloud,
  KeyRound,
  Shield,
  ShieldAlert,
  ShieldCheck,
  ShieldX,
  Sparkles,
} from "lucide-react";
import type { AiAuditRunItem, WafConfig } from "../api";
import { ErrorState, SkeletonCard } from "./UiPrimitives";

export interface SecurityOverviewData {
  waf: WafConfig | null;
  bannedCount: number;
  latestAudit: AiAuditRunItem | null;
  cloudflareConfigured: boolean;
  cloudflareZoneName: string;
}

export type SecurityLevel = "safe" | "warn" | "danger";

export interface SecurityPostureEval {
  level: SecurityLevel;
  label: "Aman" | "Waspada" | "Bahaya";
  subtitle: string;
  colorVar: string;
  bgVar: string;
  borderVar: string;
  ufwActive: boolean;
  wafEnabled: boolean;
  wafRulesActive: number;
  sshFail24h: number;
  panelFail24h: number;
  anomalyFilesCount: number;
  sitesWithoutSslCount: number;
  criticalFindingsCount: number;
}

function arrayLen(val: unknown): number {
  return Array.isArray(val) ? val.length : 0;
}

export function evaluateSecurityPosture(
  data: SecurityOverviewData,
  agentConnected: boolean,
): SecurityPostureEval {
  const sig = data.latestAudit?.signals_summary ?? {};
  const ufwActive =
    typeof sig.ufw_active === "boolean" ? sig.ufw_active : true;
  const wafEnabled = data.waf?.enabled ?? false;
  const wafRulesActive = data.waf
    ? [
        data.waf.block_sqli,
        data.waf.block_xss,
        data.waf.block_lfi,
        data.waf.block_scanners,
        data.waf.rate_limit_login,
      ].filter(Boolean).length
    : 0;
  const sshFail24h = Number(sig.ssh_failed_logins_24h ?? 0) || 0;
  const panelFail24h = Number(sig.panel_failed_auth_24h ?? 0) || 0;
  const suspiciousFilesCount = arrayLen(sig.suspicious_web_files);
  const worldWritableCount = arrayLen(sig.world_writable_web_paths);
  const anomalyFilesCount = suspiciousFilesCount + worldWritableCount;
  const sitesWithoutSslCount = arrayLen(sig.sites_without_ssl);
  const criticalFindingsCount = Array.isArray(data.latestAudit?.findings)
    ? data.latestAudit!.findings.filter(
        (f) => f.severity.toLowerCase() === "critical",
      ).length
    : 0;

  const dangerReasons: string[] = [];
  if (!agentConnected) dangerReasons.push("agentd terputus");
  if (!wafEnabled) dangerReasons.push("Nginx WAF nonaktif");
  if (!ufwActive) dangerReasons.push("UFW Firewall mati");
  if (anomalyFilesCount > 0) dangerReasons.push(`${anomalyFilesCount} file web mencurigakan`);
  if (criticalFindingsCount > 0) dangerReasons.push(`${criticalFindingsCount} temuan CRITICAL`);
  if (data.latestAudit != null && data.latestAudit.score < 55) {
    dangerReasons.push(`skor AI Audit rendah (${data.latestAudit.score}/100)`);
  }

  if (dangerReasons.length > 0) {
    return {
      level: "danger",
      label: "Bahaya",
      subtitle: `Tindakan segera diperlukan: ${dangerReasons.join(" · ")}.`,
      colorVar: "var(--status-danger)",
      bgVar: "var(--status-danger-bg)",
      borderVar: "var(--status-danger-border)",
      ufwActive,
      wafEnabled,
      wafRulesActive,
      sshFail24h,
      panelFail24h,
      anomalyFilesCount,
      sitesWithoutSslCount,
      criticalFindingsCount,
    };
  }

  const warnReasons: string[] = [];
  if (!data.latestAudit) warnReasons.push("belum pernah menjalankan AI Security Audit");
  else if (data.latestAudit.score < 80) {
    warnReasons.push(`skor AI Audit ${data.latestAudit.score}/100 perlu perhatian`);
  }
  if (sitesWithoutSslCount > 0) warnReasons.push(`${sitesWithoutSslCount} situs tanpa SSL`);
  if (panelFail24h >= 10) warnReasons.push(`${panelFail24h} gagal login panel (24j)`);
  if (!data.cloudflareConfigured) warnReasons.push("Cloudflare Edge belum dihubungkan");

  if (warnReasons.length > 0) {
    return {
      level: "warn",
      label: "Waspada",
      subtitle: `Perlu perhatian: ${warnReasons.join(" · ")}.`,
      colorVar: "var(--status-warn)",
      bgVar: "var(--status-warn-bg)",
      borderVar: "var(--status-warn-border)",
      ufwActive,
      wafEnabled,
      wafRulesActive,
      sshFail24h,
      panelFail24h,
      anomalyFilesCount,
      sitesWithoutSslCount,
      criticalFindingsCount,
    };
  }

  return {
    level: "safe",
    label: "Aman",
    subtitle: "Seluruh lapisan pertahanan aktif (UFW, WAF, RealIP Cloudflare) dan bebas anomali kritis.",
    colorVar: "var(--status-safe)",
    bgVar: "var(--status-safe-bg)",
    borderVar: "var(--status-safe-border)",
    ufwActive,
    wafEnabled,
    wafRulesActive,
    sshFail24h,
    panelFail24h,
    anomalyFilesCount,
    sitesWithoutSslCount,
    criticalFindingsCount,
  };
}

export function SecurityOverviewCard({
  data,
  agentConnected,
  loading,
  error,
  onRetry,
  onOpenSecurity,
}: {
  data: SecurityOverviewData | null;
  agentConnected: boolean;
  loading: boolean;
  error: string;
  onRetry: () => void;
  onOpenSecurity?: () => void;
}) {
  if (loading && !data) {
    return <SkeletonCard rows={3} />;
  }

  if (error && !data) {
    return (
      <ErrorState
        title="Statistik keamanan tidak tersedia"
        message={error}
        onRetry={onRetry}
      />
    );
  }

  if (!data) return null;

  const posture = evaluateSecurityPosture(data, agentConnected);
  const scoreColor =
    !data.latestAudit
      ? "var(--status-warn)"
      : data.latestAudit.score >= 80
        ? "var(--status-safe)"
        : data.latestAudit.score >= 55
          ? "var(--status-warn)"
          : "var(--status-danger)";

  return (
    <section
      aria-label="Statistik Sistem Keamanan"
      className="rounded-xl border overflow-hidden"
      style={{
        background: "var(--bg-surface)",
        borderColor: posture.borderVar,
      }}
    >
      {/* Header Banner + Traffic-Light Indicator */}
      <div
        className="px-5 py-4 border-b flex flex-wrap items-center justify-between gap-3"
        style={{
          background: posture.bgVar,
          borderColor: posture.borderVar,
        }}
      >
        <div className="flex items-start sm:items-center gap-3 min-w-0">
          <div
            className="w-10 h-10 rounded-xl border flex items-center justify-center shrink-0"
            style={{
              background: "var(--bg-surface)",
              borderColor: posture.borderVar,
              color: posture.colorVar,
            }}
          >
            {posture.level === "safe" && <ShieldCheck className="w-5 h-5" />}
            {posture.level === "warn" && <ShieldAlert className="w-5 h-5" />}
            {posture.level === "danger" && <ShieldX className="w-5 h-5" />}
          </div>
          <div className="min-w-0 space-y-0.5">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-sm font-semibold" style={{ color: "var(--text-primary)" }}>
                Statistik Sistem Keamanan
              </h2>
              {/* 3-Level Traffic Light Pill */}
              <span
                className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-semibold border"
                style={{
                  background: "var(--bg-surface)",
                  borderColor: posture.borderVar,
                  color: posture.colorVar,
                }}
              >
                <span
                  aria-hidden="true"
                  className="inline-flex items-center gap-1"
                >
                  <span
                    className="w-2 h-2 rounded-full"
                    style={{
                      background: "var(--status-safe)",
                      opacity: posture.level === "safe" ? 1 : 0.22,
                    }}
                  />
                  <span
                    className="w-2 h-2 rounded-full"
                    style={{
                      background: "var(--status-warn)",
                      opacity: posture.level === "warn" ? 1 : 0.22,
                    }}
                  />
                  <span
                    className="w-2 h-2 rounded-full"
                    style={{
                      background: "var(--status-danger)",
                      opacity: posture.level === "danger" ? 1 : 0.22,
                    }}
                  />
                </span>
                {posture.label.toUpperCase()}
              </span>
            </div>
            <p className="text-xs leading-relaxed" style={{ color: "var(--text-secondary)" }}>
              {posture.subtitle}
            </p>
          </div>
        </div>

        {onOpenSecurity && (
          <button
            type="button"
            onClick={onOpenSecurity}
            className="min-h-10 px-3.5 rounded-lg border inline-flex items-center gap-1.5 text-xs font-semibold shrink-0 active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
            style={{
              background: "var(--bg-surface)",
              borderColor: posture.borderVar,
              color: "var(--text-primary)",
            }}
          >
            Kelola Keamanan & AI Audit
            <ArrowUpRight className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      {/* 5 Compact Security Stat Tiles */}
      <div className="p-4 grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
        <div
          className="rounded-lg border p-3.5 space-y-1 min-w-0"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
              Skor AI Audit
            </span>
            <Sparkles className="w-3.5 h-3.5 shrink-0" style={{ color: scoreColor }} />
          </div>
          <p className="text-lg font-bold font-mono truncate" style={{ color: scoreColor }}>
            {data.latestAudit ? `${data.latestAudit.score}/100` : "Belum Audit"}
          </p>
          <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
            {data.latestAudit
              ? new Date(data.latestAudit.created_at).toLocaleString("id-ID", {
                  day: "2-digit",
                  month: "short",
                  hour: "2-digit",
                  minute: "2-digit",
                })
              : "Klik untuk audit AI"}
          </p>
        </div>

        <div
          className="rounded-lg border p-3.5 space-y-1 min-w-0"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
              Firewall & WAF
            </span>
            <Shield
              className="w-3.5 h-3.5 shrink-0"
              style={{
                color:
                  posture.ufwActive && posture.wafEnabled
                    ? "var(--status-safe)"
                    : "var(--status-danger)",
              }}
            />
          </div>
          <p
            className="text-sm font-semibold truncate"
            style={{
              color:
                posture.ufwActive && posture.wafEnabled
                  ? "var(--status-safe)"
                  : "var(--status-danger)",
            }}
          >
            UFW {posture.ufwActive ? "ON" : "OFF"} · WAF {posture.wafEnabled ? "ON" : "OFF"}
          </p>
          <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
            {posture.wafRulesActive}/5 aturan proteksi aktif
          </p>
        </div>

        <div
          className="rounded-lg border p-3.5 space-y-1 min-w-0"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
              IP Diblokir (IPS)
            </span>
            <Ban className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--accent-primary)" }} />
          </div>
          <p className="text-lg font-bold font-mono truncate" style={{ color: "var(--text-primary)" }}>
            {data.bannedCount}
          </p>
          <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
            Sinkron UFW & Nginx IPS
          </p>
        </div>

        <div
          className="rounded-lg border p-3.5 space-y-1 min-w-0"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
              Gagal Login (24j)
            </span>
            <KeyRound
              className="w-3.5 h-3.5 shrink-0"
              style={{
                color:
                  posture.panelFail24h >= 10
                    ? "var(--status-warn)"
                    : "var(--text-secondary)",
              }}
            />
          </div>
          <p className="text-sm font-semibold font-mono truncate" style={{ color: "var(--text-primary)" }}>
            SSH {posture.sshFail24h} · Panel {posture.panelFail24h}
          </p>
          <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
            SSH Key-Only + Rate Limit
          </p>
        </div>

        <div
          className="rounded-lg border p-3.5 space-y-1 min-w-0 col-span-2 sm:col-span-1"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs truncate" style={{ color: "var(--text-secondary)" }}>
              Web & Cloudflare
            </span>
            <Cloud
              className="w-3.5 h-3.5 shrink-0"
              style={{
                color:
                  posture.anomalyFilesCount > 0
                    ? "var(--status-danger)"
                    : data.cloudflareConfigured
                      ? "var(--status-safe)"
                      : "var(--status-warn)",
              }}
            />
          </div>
          <p
            className="text-sm font-semibold truncate"
            style={{
              color:
                posture.anomalyFilesCount > 0
                  ? "var(--status-danger)"
                  : "var(--status-safe)",
            }}
          >
            {posture.anomalyFilesCount} Anomali File
          </p>
          <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
            CF Edge: {data.cloudflareConfigured ? data.cloudflareZoneName || "Aktif" : "Belum Aktif"}
          </p>
        </div>
      </div>
    </section>
  );
}
