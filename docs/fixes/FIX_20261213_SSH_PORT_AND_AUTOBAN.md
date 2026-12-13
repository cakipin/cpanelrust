# FIX Record: Custom SSH Port (Anti-Lockout Ubuntu 26.04 `ssh.socket`) & Auto-Blokir IP (Login Form & SSH)

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-13` |
| **Severity** | `P1` (Hardening Keamanan SSH & IPS Otomatis) |
| **Rencana Terkait** | `docs/plans/PLAN_20261213_SSH_PORT_AND_AUTOBAN.md` |
| **Branch** | `main` |
| **Agen Pelaksana** | `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |
| **Status** | `VERIFIED & DEPLOYED` |

---

## 1. Ringkasan Fitur & Perubahan (Surgical Diff)

| File | Perubahan |
| :--- | :--- |
| `crates/db/migrations/0015_ssh_port_and_autoban.sql` *(NEW)* | Tambah kolom `ssh_port`, `auto_ban_login`, `login_fail_threshold`, `login_ban_mins`, `auto_ban_ssh`, `ssh_fail_threshold`, `ssh_ban_mins` pada `waf_config`. |
| `crates/db/src/security.rs` | Update `WafConfigRow`, `get_waf_config`, `update_waf_config`; tambah `update_ssh_port`, `purge_expired_banned_ips`, `is_ip_banned`. |
| `crates/proto/proto/agent.proto` | Tambah `ConfigureSshPortRequest`, `ConfigureSshPortResponse`, dan RPC `ConfigureSshPort`. |
| `crates/sys-os/src/security_suite.rs` | Implementasi `validate_ssh_port` & `configure_ssh_port` 5-langkah anti-lockout (buka UFW baru → tulis `sshd_config.d` & `sshd -t` → tulis `ssh.socket.d` + `daemon-reload` + restart → verifikasi `ss -tlnH` + rollback otomatis bila gagal → tutup UFW lama) + unit test `validate_ssh_port_and_dry_run_configure`. |
| `apps/agentd/src/service.rs` | Handler gRPC `configure_ssh_port`. |
| `apps/panel-api/src/{agent_client,security_suite,auth,worker,main}.rs` | Endpoint `PUT /api/v1/security/ssh-port`, extend `get_waf`/`update_waf`, `record_login_failure_and_autoban` (hook di `auth::login` per `x-real-ip` dengan anti-ban Cloudflare/localhost), dan `run_autoban_maintenance` tiap 2 menit di `worker.rs` (auto-ban `top_ssh_attackers` + auto-unban expired). |
| `frontend/src/{api.ts,components/SecurityAutoBanCard.tsx,pages/SecuritySuiteTabs.tsx,pages/FirewallSshPage.tsx}` | Tambah `SshPortCard` (dengan `ConfirmModal` perintah `ssh -p <port>`) di tab **SSH Public Keys** dan `AutoBanSettingsCard` (2 Toggle Switch ON/OFF + threshold + durasi + badge Anti-Ban Localhost & Cloudflare) di tab **WAF & IPS**. |

---

## 2. Bukti Verifikasi & Keamanan (After)

- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (86 passed, 0 failed)**
- `cd frontend && npm run build`: **PASS (`tsc --noEmit` + Vite `index-CTBv13Rp.js`, 0 errors)**
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd -p panel-api`: **PASS (19.77s)**
- **Live VPS (`139.190.105.108`):**
  - Migrasi `0015` (`ALTER TABLE`) sukses: `ssh_port = 22`, `auto_ban_login = f`, `login_fail_threshold = 5`, `login_ban_mins = 60`, `auto_ban_ssh = f`, `ssh_fail_threshold = 10`, `ssh_ban_mins = 1440`.
  - Layanan aktif: `cpanelrust-agentd`, `cpanelrust-api`, `nginx`, `postgresql`, `mariadb` semua **`active`**.
  - `PUT https://cpanelrust.webmu.dev/api/v1/security/ssh-port` unauth → **`HTTP 401 {"error":"unauthorized"}`**.
  - Frontend memuat bundle baru `index-CTBv13Rp.js` (**`HTTP 200`**); neighbor sites (`chat.webmu.dev`, `teswp.webmu.dev`, `tesnode.webmu.dev`) semua **`HTTP 200`**.
- **Security Self-Check (Guardrail 11):** **`SAFE (7/7 poin terverifikasi)`** — `require_admin` (`SystemAdmin` + 2FA) pada `PUT /security/ssh-port` & `PUT /security/waf`, validasi port ketat, rollback otomatis bila `sshd -t` / `ss` gagal, dan `is_safe_public_ban_ip` melindungi localhost, private LAN, & seluruh CIDR Cloudflare Edge.
