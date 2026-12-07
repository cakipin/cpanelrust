import { Copy, Eye, EyeOff, KeyRound, Lock, Moon, ShieldCheck, Sun } from "lucide-react";
import QRCode from "qrcode";
import { useEffect, useState, type FormEvent } from "react";
import { ApiClientError, api, setCsrfToken, type SessionInfo } from "../api";
import type { ToastKind } from "../components/UiPrimitives";

export function LoginPage({
  session,
  dark,
  onToggleTheme,
  onAuthenticated,
  onToast,
}: {
  session: SessionInfo | null;
  dark: boolean;
  onToggleTheme: () => void;
  onAuthenticated: (next: SessionInfo) => void;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [code, setCode] = useState("");
  const [enrollData, setEnrollData] = useState<{ otpauth_url: string; secret_base32: string } | null>(null);
  const [qrDataUrl, setQrDataUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [errMsg, setErrMsg] = useState("");

  useEffect(() => {
    let active = true;
    if (!enrollData?.otpauth_url) {
      setQrDataUrl("");
      return;
    }
    QRCode.toDataURL(enrollData.otpauth_url, { width: 192, margin: 2 })
      .then((url) => {
        if (active) setQrDataUrl(url);
      })
      .catch(() => {
        if (active) setQrDataUrl("");
      });
    return () => {
      active = false;
    };
  }, [enrollData?.otpauth_url]);

  const step = session?.mfa === "enroll" ? "enroll" : session?.mfa === "required" ? "verify" : "login";

  async function handleLogin(e: FormEvent) {
    e.preventDefault();
    setErrMsg("");
    setBusy(true);
    try {
      const res = await api.login(username.trim(), password);
      setCsrfToken(res.csrf);
      onAuthenticated(res);
      if (res.mfa === "enroll") {
        const enrolled = await api.totpEnroll();
        setEnrollData(enrolled);
      }
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 429) {
        setErrMsg("Akun terkunci sementara karena terlalu banyak percobaan gagal.");
      } else if (err instanceof ApiClientError && err.status === 403) {
        setErrMsg("Permintaan ditolak oleh Origin/CSRF guard (HTTP 403).");
      } else if (err instanceof ApiClientError && err.status === 401) {
        setErrMsg("Username atau kata sandi tidak valid (minimal 12 karakter).");
      } else {
        const msg = err instanceof Error ? err.message : "unknown_error";
        setErrMsg(`Gagal menghubungi server (${msg}).`);
      }
    } finally {
      setBusy(false);
    }
  }

  async function handleStartEnroll() {
    setErrMsg("");
    setBusy(true);
    try {
      const enrolled = await api.totpEnroll();
      setEnrollData(enrolled);
    } catch {
      setErrMsg("Gagal membuat secret TOTP. Coba muat ulang.");
    } finally {
      setBusy(false);
    }
  }

  async function handleVerifyTotp(e: FormEvent) {
    e.preventDefault();
    setErrMsg("");
    setBusy(true);
    try {
      await api.totpVerify(code.trim());
      const me = await api.me();
      setCsrfToken(me.csrf);
      onAuthenticated(me);
      onToast("success", "2FA aktif dan terverifikasi.");
    } catch {
      setErrMsg("Kode TOTP salah atau kedaluwarsa.");
    } finally {
      setBusy(false);
    }
  }

  async function copySecret() {
    if (!enrollData) return;
    await navigator.clipboard.writeText(enrollData.secret_base32);
    onToast("info", "Secret Base32 disalin.");
  }

  return (
    <div
      className="min-h-screen flex flex-col items-center justify-center p-4"
      style={{
        background: "var(--bg-canvas)",
        color: "var(--text-primary)",
        paddingBottom: "calc(env(safe-area-inset-bottom) + 1rem)",
      }}
    >
      <div className="w-full max-w-md space-y-6">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <img
              src="/logo.png"
              alt="CPanelRust"
              className="w-9 h-9 object-contain shrink-0"
            />
            <div>
              <h1 className="text-lg font-semibold leading-tight">CPanelRust</h1>
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                Single-Node Control Plane
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onToggleTheme}
            aria-label={dark ? "Aktifkan mode terang" : "Aktifkan mode gelap"}
            className="w-12 h-12 rounded-lg border flex items-center justify-center active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            {dark ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
          </button>
        </div>

        <div
          className="rounded-xl border p-6 shadow-sm space-y-5"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          {step === "login" && (
            <form onSubmit={handleLogin} className="space-y-4">
              <div className="flex items-center gap-2">
                <Lock className="w-4 h-4" style={{ color: "var(--accent-primary)" }} />
                <h2 className="text-base font-semibold">Masuk ke Panel</h2>
              </div>

              <div>
                <label htmlFor="rp-user" className="block text-sm font-medium mb-1.5">
                  Username
                </label>
                <input
                  id="rp-user"
                  type="text"
                  autoComplete="username"
                  required
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  className="w-full h-12 px-3 rounded-lg border text-sm focus-visible:ring-2 outline-none"
                  style={{
                    background: "var(--bg-canvas)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }}
                />
              </div>

              <div>
                <label htmlFor="rp-pass" className="block text-sm font-medium mb-1.5">
                  Kata Sandi
                </label>
                <div className="relative">
                  <input
                    id="rp-pass"
                    type={showPassword ? "text" : "password"}
                    autoComplete="current-password"
                    required
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    className="w-full h-12 pl-3 pr-12 rounded-lg border text-sm focus-visible:ring-2 outline-none"
                    style={{
                      background: "var(--bg-canvas)",
                      borderColor: "var(--border-strong)",
                      color: "var(--text-primary)",
                    }}
                  />
                  <button
                    type="button"
                    onClick={() => setShowPassword((v) => !v)}
                    aria-label={showPassword ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"}
                    className="absolute right-0 top-0 h-12 w-12 flex items-center justify-center rounded-r-lg focus-visible:ring-2 cursor-pointer"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {showPassword ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                  </button>
                </div>
              </div>

              {errMsg && (
                <p className="text-sm font-medium" style={{ color: "var(--accent-primary)" }} role="alert">
                  {errMsg}
                </p>
              )}

              <button
                type="submit"
                disabled={busy}
                className="w-full min-h-12 rounded-lg text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer disabled:opacity-60"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                {busy ? "Memeriksa..." : "Masuk"}
              </button>
            </form>
          )}

          {(step === "enroll" || step === "verify") && (
            <form onSubmit={handleVerifyTotp} className="space-y-4">
              <div className="flex items-center gap-2">
                <ShieldCheck className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
                <h2 className="text-base font-semibold">
                  {step === "enroll" ? "Aktivasi Wajib 2FA (TOTP)" : "Verifikasi 2FA (TOTP)"}
                </h2>
              </div>

              <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                {step === "enroll"
                  ? "System Admin wajib mengaktifkan 2FA sebelum membuka dashboard. Masukkan secret berikut ke aplikasi Authenticator."
                  : "Masukkan kode 6 digit dari aplikasi Authenticator Anda."}
              </p>

              {step === "enroll" && !enrollData && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleStartEnroll}
                  className="w-full min-h-12 rounded-lg border text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer"
                  style={{
                    background: "var(--bg-canvas)",
                    borderColor: "var(--border-strong)",
                    color: "var(--text-primary)",
                  }}
                >
                  Generate Secret TOTP
                </button>
              )}

              {enrollData && (
                <div
                  className="rounded-lg border p-3 space-y-3 text-xs"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
                >
                  {qrDataUrl && (
                    <div
                      className="rounded-lg border p-2 w-fit mx-auto"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <img
                        src={qrDataUrl}
                        alt="QR Code Aktivasi 2FA TOTP"
                        className="w-44 h-44 rounded-lg mx-auto"
                      />
                    </div>
                  )}
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium" style={{ color: "var(--text-secondary)" }}>
                      Secret Base32
                    </span>
                    <button
                      type="button"
                      onClick={copySecret}
                      className="inline-flex items-center gap-1 px-2 py-1 rounded border text-xs cursor-pointer"
                      style={{ borderColor: "var(--border-subtle)", color: "var(--accent-primary)" }}
                    >
                      <Copy className="w-3.5 h-3.5" /> Salin
                    </button>
                  </div>
                  <code className="block font-mono text-sm break-all select-all">
                    {enrollData.secret_base32}
                  </code>
                  <p className="truncate" style={{ color: "var(--text-muted)" }} title={enrollData.otpauth_url}>
                    {enrollData.otpauth_url}
                  </p>
                </div>
              )}

              <div>
                <label htmlFor="rp-totp" className="block text-sm font-medium mb-1.5">
                  Kode 6 Digit
                </label>
                <div className="relative">
                  <KeyRound
                    className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2"
                    style={{ color: "var(--text-muted)" }}
                  />
                  <input
                    id="rp-totp"
                    type="text"
                    inputMode="numeric"
                    pattern="[0-9]{6}"
                    maxLength={6}
                    required
                    placeholder="000000"
                    value={code}
                    onChange={(e) => setCode(e.target.value.replace(/\D/g, "").slice(0, 6))}
                    className="w-full h-12 pl-9 pr-3 rounded-lg border text-sm font-mono tracking-widest focus-visible:ring-2 outline-none"
                    style={{
                      background: "var(--bg-canvas)",
                      borderColor: "var(--border-strong)",
                      color: "var(--text-primary)",
                    }}
                  />
                </div>
              </div>

              {errMsg && (
                <p className="text-sm font-medium" style={{ color: "var(--accent-primary)" }} role="alert">
                  {errMsg}
                </p>
              )}

              <button
                type="submit"
                disabled={busy || code.length !== 6}
                className="w-full min-h-12 rounded-lg text-sm font-medium active:scale-[0.98] focus-visible:ring-2 cursor-pointer disabled:opacity-60"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                {busy ? "Memverifikasi..." : "Verifikasi & Masuk"}
              </button>
            </form>
          )}
        </div>
      </div>
    </div>
  );
}
