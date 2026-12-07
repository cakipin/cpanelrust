import { Bell, LogOut, Moon, Sun } from "lucide-react";
import { useState } from "react";
import type { SessionInfo } from "../api";
import type { NavId } from "../components/AppShell";
import { EmptyState, type ToastKind } from "../components/UiPrimitives";
import { AdminInstanceTab, AdminUsersTab } from "./AdminAreaPage";

const MODULE_META: Record<
  Exclude<NavId, "dashboard" | "sites" | "databases" | "docker" | "firewall" | "backups" | "audit" | "settings">,
  { title: string; batch: string; desc: string; icon: typeof Bell }
> = {
  alerts: {
    title: "Alerts & Tokens",
    batch: "Batch 7 (EPIC-402)",
    desc: "Notifikasi Webhook/Telegram/Discord/Slack/SMTP dengan SSRF Guard dan Scoped PAT.",
    icon: Bell,
  },
};

export function ModulePlaceholderPage({
  nav,
}: {
  nav: Exclude<NavId, "dashboard" | "sites" | "databases" | "docker" | "firewall" | "backups" | "audit" | "settings">;
}) {
  const meta = MODULE_META[nav];
  const Icon = meta.icon;
  return (
    <EmptyState
      icon={<Icon className="w-6 h-6" />}
      title={`${meta.title} — ${meta.batch}`}
      description={meta.desc}
    />
  );
}

export function SettingsPage({
  session,
  dark,
  onToggleTheme,
  onRequestLogout,
  onToast,
}: {
  session: SessionInfo;
  dark: boolean;
  onToggleTheme: () => void;
  onRequestLogout: () => void;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [tab, setTab] = useState<"profile" | "users" | "instance">("profile");
  const isAdmin = session.user.role === "system_admin";

  return (
    <div className="space-y-5">
      {isAdmin && (
        <div
          className="flex flex-wrap gap-1 border-b"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          {(
            [
              { id: "profile", label: "Profile & Sesi" },
              { id: "users", label: "Users & Roles" },
              { id: "instance", label: "Instance & Services" },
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
      )}

      {tab === "users" && isAdmin && (
        <AdminUsersTab currentUserId={session.user.id} onToast={onToast} />
      )}

      {tab === "instance" && isAdmin && <AdminInstanceTab onToast={onToast} />}

      {tab === "profile" && (
        <div className="space-y-4 max-w-2xl">
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <h2 className="text-base font-semibold">Sesi & Keamanan</h2>
        <dl className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-sm">
          <div>
            <dt style={{ color: "var(--text-muted)" }}>Username</dt>
            <dd className="font-medium">{session.user.username}</dd>
          </div>
          <div>
            <dt style={{ color: "var(--text-muted)" }}>Peran</dt>
            <dd className="font-mono text-xs pt-0.5">{session.user.role}</dd>
          </div>
          <div>
            <dt style={{ color: "var(--text-muted)" }}>Status 2FA</dt>
            <dd className="font-medium">{session.mfa}</dd>
          </div>
          <div>
            <dt style={{ color: "var(--text-muted)" }}>Versi Panel</dt>
            <dd className="font-mono text-xs pt-0.5">v0.1.0 (MVP Batch 1)</dd>
          </div>
        </dl>
      </div>

      <div
        className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div>
          <h2 className="text-base font-semibold">Tampilan</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Mode saat ini: {dark ? "Gelap (Dark)" : "Terang (Light)"}
          </p>
        </div>
        <button
          type="button"
          onClick={onToggleTheme}
          className="min-h-12 px-4 rounded-lg border inline-flex items-center gap-2 text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          {dark ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
          {dark ? "Ganti ke Terang" : "Ganti ke Gelap"}
        </button>
      </div>

      <div
        className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div>
          <h2 className="text-base font-semibold">Akhiri Sesi</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Mencabut token sesi di server dan menghapus cookie.
          </p>
        </div>
        <button
          type="button"
          onClick={onRequestLogout}
          className="min-h-12 px-4 rounded-lg inline-flex items-center gap-2 text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <LogOut className="w-4 h-4" />
          Keluar Sekarang
        </button>
      </div>
        </div>
      )}
    </div>
  );
}
