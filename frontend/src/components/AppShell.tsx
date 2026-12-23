import {
  Activity,
  Bell,
  Check,
  ChevronLeft,
  ChevronRight,
  Container,
  Copy,
  Database,
  FileText,
  Globe,
  HardDrive,
  LogOut,
  Menu,
  Moon,
  Server,
  Settings,
  Shield,
  Sun,
  X,
} from "lucide-react";
import { useState, type ReactNode } from "react";
import type { UserInfo } from "../api";

export type NavId =
  | "dashboard"
  | "sites"
  | "databases"
  | "docker"
  | "firewall"
  | "backups"
  | "alerts"
  | "audit"
  | "settings";

export const NAV_ITEMS: Array<{ id: NavId; label: string; icon: typeof Activity; badge?: string }> = [
  { id: "dashboard", label: "Dashboard", icon: Activity },
  { id: "sites", label: "Sites", icon: Globe },
  { id: "databases", label: "Databases", icon: Database },
  { id: "docker", label: "Docker", icon: Container },
  { id: "firewall", label: "Firewall & SSH", icon: Shield },
  { id: "backups", label: "Backups", icon: HardDrive },
  { id: "alerts", label: "Alerts", icon: Bell },
  { id: "audit", label: "Audit Log", icon: FileText },
  { id: "settings", label: "Settings", icon: Settings },
];

export function allowedNavIdsForRole(role: string): NavId[] {
  if (role === "system_admin") {
    return ["dashboard", "sites", "databases", "docker", "firewall", "backups", "alerts", "audit", "settings"];
  }
  if (role === "tenant_admin") {
    return ["sites", "databases", "docker", "backups"];
  }
  return ["sites", "databases"];
}

export function AppShell({
  activeNav,
  onSelectNav,
  user,
  serverIp,
  dark,
  onToggleTheme,
  onRequestLogout,
  children,
}: {
  activeNav: NavId;
  onSelectNav: (id: NavId) => void;
  user: UserInfo;
  serverIp?: string | null;
  dark: boolean;
  onToggleTheme: () => void;
  onRequestLogout: () => void;
  children: ReactNode;
}) {
  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [copiedIp, setCopiedIp] = useState(false);

  function handleCopyIp() {
    if (!serverIp) return;
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(serverIp);
    }
    setCopiedIp(true);
    window.setTimeout(() => setCopiedIp(false), 2000);
  }
  const allowedIds = allowedNavIdsForRole(user.role);
  const visibleNavItems = NAV_ITEMS.filter((item) => allowedIds.includes(item.id));

  const navList = (isCollapsed: boolean, closeMobile?: () => void) => (
    <nav className="flex-1 px-2 py-4 space-y-1 overflow-y-auto" aria-label="Navigasi utama">
      {visibleNavItems.map((item) => {
        const Icon = item.icon;
        const active = activeNav === item.id;
        return (
          <button
            key={item.id}
            type="button"
            title={isCollapsed ? item.label : undefined}
            aria-label={item.label}
            aria-current={active ? "page" : undefined}
            onClick={() => {
              onSelectNav(item.id);
              closeMobile?.();
            }}
            className={`group relative w-full min-h-12 flex items-center rounded-lg text-sm font-medium transition-colors active:scale-[0.98] focus-visible:ring-2 cursor-pointer ${
              isCollapsed ? "justify-center px-2" : "gap-3 px-3"
            }`}
            style={{
              background: active ? "var(--bg-canvas)" : "transparent",
              color: active ? "var(--accent-primary)" : "var(--text-secondary)",
              borderLeft: active && !isCollapsed ? "3px solid var(--accent-primary)" : "3px solid transparent",
            }}
          >
            <Icon className="w-5 h-5 shrink-0" />
            {!isCollapsed && (
              <>
                <span className="flex-1 text-left truncate">{item.label}</span>
                {item.badge && (
                  <span
                    className="text-[11px] px-1.5 py-0.5 rounded border"
                    style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
                  >
                    {item.badge}
                  </span>
                )}
              </>
            )}
          </button>
        );
      })}
    </nav>
  );

  const currentLabel = NAV_ITEMS.find((n) => n.id === activeNav)?.label ?? "CPanelRust";

  return (
    <div className="min-h-screen flex" style={{ background: "var(--bg-canvas)", color: "var(--text-primary)" }}>
      {/* Desktop Dual-State Sidebar Rail */}
      <aside
        className={`hidden md:flex flex-col shrink-0 border-r sticky top-0 h-screen ${collapsed ? "w-[68px]" : "w-64"}`}
        style={{
          background: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
          transition: "width 0.25s cubic-bezier(0.4, 0, 0.2, 1)",
        }}
      >
        <div
          className={`h-16 flex items-center border-b px-3 ${collapsed ? "justify-center" : "justify-between"}`}
          style={{ borderColor: "var(--border-subtle)" }}
        >
          {collapsed ? (
            <button
              type="button"
              onClick={() => setCollapsed(false)}
              title="CPanelRust — Buka sidebar"
              aria-label="CPanelRust — Buka sidebar"
              className="w-10 h-10 rounded-lg flex items-center justify-center hover:opacity-85 active:scale-[0.98] focus-visible:ring-2 cursor-pointer transition"
            >
              <img src="/logo.png" alt="CPanelRust" className="w-8 h-8 object-contain" />
            </button>
          ) : (
            <>
              <div className="flex items-center gap-2 min-w-0">
                <img
                  src="/logo.png"
                  alt="CPanelRust"
                  className="w-8 h-8 object-contain shrink-0"
                />
                <span className="font-semibold text-base truncate">CPanelRust</span>
              </div>
              <button
                type="button"
                onClick={() => setCollapsed(true)}
                title="Lipat sidebar"
                aria-label="Lipat sidebar"
                className="w-10 h-10 rounded-lg flex items-center justify-center border hover:opacity-80 active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
                style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                <ChevronLeft className="w-4 h-4" />
              </button>
            </>
          )}
        </div>

        {navList(collapsed)}

        <div className="p-3 border-t space-y-2" style={{ borderColor: "var(--border-subtle)" }}>
          <div className={`flex items-center ${collapsed ? "justify-center" : "gap-2.5 px-1"}`}>
            <div
              className="w-8 h-8 rounded-full flex items-center justify-center text-xs font-semibold shrink-0 border"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              {user.username.slice(0, 2).toUpperCase()}
            </div>
            {!collapsed && (
              <div className="min-w-0 flex-1">
                <p className="text-sm font-medium truncate">{user.username}</p>
                <p className="text-xs truncate" style={{ color: "var(--text-muted)" }}>
                  {user.role}
                </p>
              </div>
            )}
          </div>
        </div>
      </aside>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="fixed inset-0 z-40 md:hidden flex">
          <div
            className="fixed inset-0"
            style={{ background: "rgba(9, 13, 22, 0.5)" }}
            onClick={() => setMobileOpen(false)}
          />
          <aside
            className="relative z-10 w-64 max-w-[82vw] h-full flex flex-col border-r"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div
              className="h-16 flex items-center justify-between px-4 border-b"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center gap-2 min-w-0">
                <img src="/logo.png" alt="CPanelRust" className="w-7 h-7 object-contain shrink-0" />
                <span className="font-semibold text-base truncate">CPanelRust</span>
              </div>
              <button
                type="button"
                aria-label="Tutup menu"
                onClick={() => setMobileOpen(false)}
                className="w-12 h-12 flex items-center justify-center rounded-lg focus-visible:ring-2 cursor-pointer"
                style={{ color: "var(--text-secondary)" }}
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            {navList(false, () => setMobileOpen(false))}
          </aside>
        </div>
      )}

      {/* Main Content */}
      <div className="flex-1 min-w-0 flex flex-col">
        <header
          className="h-16 px-4 md:px-6 border-b flex items-center justify-between gap-3 shrink-0 sticky top-0 z-30"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center gap-3 min-w-0">
            <button
              type="button"
              aria-label="Buka menu navigasi"
              onClick={() => setMobileOpen(true)}
              className="md:hidden w-12 h-12 -ml-2 flex items-center justify-center rounded-lg focus-visible:ring-2 cursor-pointer"
              style={{ color: "var(--text-primary)" }}
            >
              <Menu className="w-5 h-5" />
            </button>
            {collapsed && (
              <button
                type="button"
                onClick={() => setCollapsed(false)}
                title="Buka sidebar"
                aria-label="Buka sidebar"
                className="hidden md:flex w-10 h-10 rounded-lg border items-center justify-center hover:opacity-80 active:scale-[0.98] focus-visible:ring-2 cursor-pointer shrink-0"
                style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                <ChevronRight className="w-4 h-4" />
              </button>
            )}
            {activeNav === "dashboard" ? (
              <button
                type="button"
                onClick={() => onSelectNav("dashboard")}
                title="Dashboard"
                aria-label="Dashboard CPanelRust"
                className="w-10 h-10 rounded-lg border inline-flex items-center justify-center p-1 transition active:scale-[0.98] focus-visible:ring-2 cursor-pointer shrink-0"
                style={{
                  background: dark ? "rgba(248, 250, 252, 0.94)" : "transparent",
                  borderColor: dark ? "var(--border-strong)" : "var(--border-subtle)",
                }}
              >
                <img
                  src="/home-icon.png"
                  alt="Dashboard"
                  className="w-full h-full object-contain"
                />
                <h1 className="sr-only">Dashboard</h1>
              </button>
            ) : (
              <h1 className="text-lg font-semibold truncate">{currentLabel}</h1>
            )}
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {serverIp && (
              <button
                type="button"
                onClick={handleCopyIp}
                title={copiedIp ? "IP server disalin ke clipboard" : "Klik untuk menyalin IP server"}
                aria-label={`IP Server ${serverIp}, klik untuk menyalin`}
                className="min-h-10 px-2.5 sm:px-3 rounded-lg border inline-flex items-center gap-1.5 sm:gap-2 text-xs transition active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
                style={{
                  background: "var(--bg-canvas)",
                  borderColor: copiedIp ? "var(--status-safe-border)" : "var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                <span
                  className="w-2 h-2 rounded-full shrink-0"
                  style={{ background: "var(--status-safe)" }}
                />
                <Server className="w-3.5 h-3.5 shrink-0 hidden sm:inline" style={{ color: "var(--text-muted)" }} />
                <span className="hidden lg:inline text-[11px] font-medium" style={{ color: "var(--text-muted)" }}>
                  IP
                </span>
                <span className="font-mono font-medium">{serverIp}</span>
                {copiedIp ? (
                  <Check className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--status-safe)" }} />
                ) : (
                  <Copy className="w-3.5 h-3.5 shrink-0 hidden sm:inline" style={{ color: "var(--text-muted)" }} />
                )}
              </button>
            )}
            <button
              type="button"
              onClick={onToggleTheme}
              aria-label={dark ? "Aktifkan mode terang" : "Aktifkan mode gelap"}
              className="w-12 h-12 md:w-10 md:h-10 rounded-lg border flex items-center justify-center active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
              style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              {dark ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
            <button
              type="button"
              onClick={onRequestLogout}
              aria-label="Keluar dari panel"
              className="min-h-12 md:min-h-10 px-3 rounded-lg border flex items-center gap-2 text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
              style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <LogOut className="w-4 h-4" />
              <span className="hidden sm:inline">Keluar</span>
            </button>
          </div>
        </header>

        <main
          className="flex-1 p-4 md:p-6 max-w-7xl w-full mx-auto"
          style={{ paddingBottom: "calc(env(safe-area-inset-bottom) + 1.5rem)" }}
        >
          {children}
        </main>
      </div>
    </div>
  );
}
