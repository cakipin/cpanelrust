import { Activity } from "lucide-react";
import { useState } from "react";
import { EmptyState, ErrorState, SkeletonCard } from "./UiPrimitives";

export interface ResourceSample {
  ts: number;
  cpu_percent: number;
  mem_used: number;
  mem_total: number;
  load_one: number;
}

function formatTime(ts: number): string {
  if (!ts) return "--:--";
  const d = new Date(ts * 1000);
  return d.toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function buildPath(points: Array<{ x: number; y: number }>): string {
  if (points.length === 0) return "";
  return points.map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
}

export function ResourceChart({
  samples,
  loading,
  error,
  onRetry,
}: {
  samples: ResourceSample[];
  loading: boolean;
  error: string;
  onRetry: () => void;
}) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  if (loading && samples.length === 0) {
    return <SkeletonCard rows={4} />;
  }

  if (error && samples.length === 0) {
    return <ErrorState message={error} onRetry={onRetry} />;
  }

  const width = 640;
  const height = 180;
  const padX = 36;
  const padY = 16;
  const plotW = width - padX * 2;
  const plotH = height - padY * 2;

  const cpuPoints = samples.map((s, i) => {
    const x = samples.length === 1 ? padX + plotW / 2 : padX + (i / (samples.length - 1)) * plotW;
    const clamped = Math.max(0, Math.min(100, s.cpu_percent));
    const y = padY + plotH - (clamped / 100) * plotH;
    return { x, y, val: clamped };
  });

  const ramPoints = samples.map((s, i) => {
    const x = samples.length === 1 ? padX + plotW / 2 : padX + (i / (samples.length - 1)) * plotW;
    const pct = s.mem_total > 0 ? (s.mem_used / s.mem_total) * 100 : 0;
    const clamped = Math.max(0, Math.min(100, pct));
    const y = padY + plotH - (clamped / 100) * plotH;
    return { x, y, val: clamped };
  });

  const activeSample = hoverIdx !== null && samples[hoverIdx] ? samples[hoverIdx] : samples[samples.length - 1];
  const activeCpu = activeSample ? activeSample.cpu_percent.toFixed(1) : "0.0";
  const activeRam =
    activeSample && activeSample.mem_total > 0
      ? ((activeSample.mem_used / activeSample.mem_total) * 100).toFixed(1)
      : "0.0";

  return (
    <div
      className="rounded-xl border p-5 space-y-4"
      style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Activity className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
          <div>
            <h2 className="text-base font-semibold">Grafik Resource CPU &amp; RAM</h2>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Sampling otomatis tiap 10 detik ({samples.length} titik terakhir)
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-4 text-xs font-medium">
          <span className="inline-flex items-center gap-1.5" style={{ color: "var(--accent-primary)" }}>
            <span className="w-2.5 h-2.5 rounded-full" style={{ background: "var(--accent-primary)" }} />
            CPU: {activeCpu}%
          </span>
          <span className="inline-flex items-center gap-1.5" style={{ color: "var(--info)" }}>
            <span className="w-2.5 h-2.5 rounded-full" style={{ background: "var(--info)" }} />
            RAM: {activeRam}%
          </span>
          {activeSample && (
            <span className="font-mono" style={{ color: "var(--text-muted)" }}>
              {formatTime(activeSample.ts)}
            </span>
          )}
        </div>
      </div>

      {samples.length === 0 ? (
        <EmptyState
          icon={<Activity className="w-6 h-6" />}
          title="Belum ada sampel histori"
          description="Sampler baru saja aktif. Data grafik akan muncul dalam 10 detik."
        />
      ) : (
        <div className="w-full overflow-hidden">
          <svg
            viewBox={`0 0 ${width} ${height}`}
            className="w-full h-44 select-none"
            role="img"
            aria-label="Grafik histori penggunaan CPU dan RAM"
            onMouseLeave={() => setHoverIdx(null)}
          >
            {[0, 25, 50, 75, 100].map((tick) => {
              const y = padY + plotH - (tick / 100) * plotH;
              return (
                <g key={tick}>
                  <line
                    x1={padX}
                    y1={y}
                    x2={width - padX}
                    y2={y}
                    stroke="var(--border-subtle)"
                    strokeDasharray="3 3"
                    strokeWidth="1"
                  />
                  <text
                    x={padX - 6}
                    y={y + 3}
                    textAnchor="end"
                    fontSize="10"
                    fill="var(--text-muted)"
                  >
                    {tick}%
                  </text>
                </g>
              );
            })}

            {ramPoints.length > 1 && (
              <path
                d={buildPath(ramPoints)}
                fill="none"
                stroke="var(--info)"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            )}

            {cpuPoints.length > 1 && (
              <path
                d={buildPath(cpuPoints)}
                fill="none"
                stroke="var(--accent-primary)"
                strokeWidth="2.2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            )}

            {samples.map((_, i) => {
              const x = samples.length === 1 ? padX + plotW / 2 : padX + (i / (samples.length - 1)) * plotW;
              const sliceW = samples.length > 1 ? plotW / (samples.length - 1) : plotW;
              return (
                <rect
                  key={i}
                  x={x - sliceW / 2}
                  y={padY}
                  width={Math.max(sliceW, 6)}
                  height={plotH}
                  fill="transparent"
                  onMouseEnter={() => setHoverIdx(i)}
                />
              );
            })}

            {hoverIdx !== null && cpuPoints[hoverIdx] && ramPoints[hoverIdx] && (
              <g>
                <line
                  x1={cpuPoints[hoverIdx].x}
                  y1={padY}
                  x2={cpuPoints[hoverIdx].x}
                  y2={padY + plotH}
                  stroke="var(--border-strong)"
                  strokeWidth="1"
                />
                <circle
                  cx={cpuPoints[hoverIdx].x}
                  cy={cpuPoints[hoverIdx].y}
                  r="4"
                  fill="var(--accent-primary)"
                />
                <circle
                  cx={ramPoints[hoverIdx].x}
                  cy={ramPoints[hoverIdx].y}
                  r="4"
                  fill="var(--info)"
                />
              </g>
            )}
          </svg>
        </div>
      )}
    </div>
  );
}
