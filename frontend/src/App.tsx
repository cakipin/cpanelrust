import { useCallback, useEffect, useState } from "react";
import { api, clearCsrfToken, setCsrfToken, type SessionInfo } from "./api";
import { allowedNavIdsForRole, AppShell, type NavId } from "./components/AppShell";
import { ConfirmModal, SkeletonCard, ToastContainer, type ToastItem, type ToastKind } from "./components/UiPrimitives";
import { AlertsTokensPage } from "./pages/AlertsTokensPage";
import { AuditPage } from "./pages/AuditPage";
import { BackupsPage } from "./pages/BackupsPage";
import { DashboardPage } from "./pages/DashboardPage";
import { DatabasesPage } from "./pages/DatabasesPage";
import { DockerPage } from "./pages/DockerPage";
import { FirewallSshPage } from "./pages/FirewallSshPage";
import { LoginPage } from "./pages/LoginPage";
import { SettingsPage } from "./pages/PlaceholderPages";
import { SitesPage } from "./pages/SitesPage";

export function App() {
  const [session, setSession] = useState<SessionInfo | null>(null);
  const [checking, setChecking] = useState(true);
  const [activeNav, setActiveNav] = useState<NavId>("dashboard");
  const [dark, setDark] = useState(() => localStorage.getItem("rp_theme") === "dark");
  const [logoutOpen, setLogoutOpen] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    localStorage.setItem("rp_theme", dark ? "dark" : "light");
  }, [dark]);

  const pushToast = useCallback((kind: ToastKind, message: string) => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev, { id, kind, message }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4000);
  }, []);

  useEffect(() => {
    let mounted = true;
    api
      .me()
      .then((res) => {
        if (!mounted) return;
        setCsrfToken(res.csrf);
        setSession(res);
      })
      .catch(() => {
        if (!mounted) return;
        clearCsrfToken();
        setSession(null);
      })
      .finally(() => {
        if (mounted) setChecking(false);
      });
    return () => {
      mounted = false;
    };
  }, []);

  async function confirmLogout() {
    setLoggingOut(true);
    try {
      await api.logout();
      clearCsrfToken();
      setSession(null);
      setLogoutOpen(false);
      pushToast("info", "Sesi diakhiri.");
    } catch {
      pushToast("error", "Gagal logout.");
    } finally {
      setLoggingOut(false);
    }
  }

  const readyForPanel =
    session != null && (session.user.role !== "system_admin" || session.mfa === "verified");

  useEffect(() => {
    if (!session) return;
    const allowed = allowedNavIdsForRole(session.user.role);
    if (!allowed.includes(activeNav)) {
      setActiveNav(allowed[0]);
    }
  }, [session, activeNav]);

  return (
    <>
      {checking ? (
        <div className="min-h-screen flex items-center justify-center p-6" style={{ background: "var(--bg-canvas)" }}>
          <div className="w-full max-w-md">
            <SkeletonCard rows={4} />
          </div>
        </div>
      ) : !readyForPanel ? (
        <LoginPage
          session={session}
          dark={dark}
          onToggleTheme={() => setDark((d) => !d)}
          onAuthenticated={(next) => setSession(next)}
          onToast={pushToast}
        />
      ) : (
        <AppShell
          activeNav={activeNav}
          onSelectNav={setActiveNav}
          user={session.user}
          serverIp={session.server_ip}
          dark={dark}
          onToggleTheme={() => setDark((d) => !d)}
          onRequestLogout={() => setLogoutOpen(true)}
        >
          {activeNav === "dashboard" && session.user.role === "system_admin" && (
            <DashboardPage onOpenSecurity={() => setActiveNav("firewall")} />
          )}
          {activeNav === "sites" && <SitesPage userRole={session.user.role} onToast={pushToast} />}
          {activeNav === "databases" && <DatabasesPage userRole={session.user.role} onToast={pushToast} />}
          {activeNav === "docker" && <DockerPage onToast={pushToast} />}
          {activeNav === "firewall" && <FirewallSshPage onToast={pushToast} />}
          {activeNav === "backups" && <BackupsPage onToast={pushToast} />}
          {activeNav === "alerts" && <AlertsTokensPage onToast={pushToast} />}
          {activeNav === "audit" && <AuditPage />}
          {activeNav === "settings" && (
            <SettingsPage
              session={session}
              dark={dark}
              onToggleTheme={() => setDark((d) => !d)}
              onRequestLogout={() => setLogoutOpen(true)}
              onToast={pushToast}
            />
          )}
        </AppShell>
      )}

      <ConfirmModal
        open={logoutOpen}
        title="Keluar dari CPanelRust?"
        description="Sesi Anda akan dicabut dari server dan Anda perlu masuk kembali."
        confirmLabel="Keluar"
        busy={loggingOut}
        onCancel={() => setLogoutOpen(false)}
        onConfirm={confirmLogout}
      />

      <ToastContainer
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((t) => t.id !== id))}
      />
    </>
  );
}
export default App;
