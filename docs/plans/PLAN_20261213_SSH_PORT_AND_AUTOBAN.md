# Task Plan & Scope: Custom SSH Port (Anti-Lockout Ubuntu 26.04 `ssh.socket`) & Auto-Blokir IP (Login Form & SSH)

| Field | Nilai |
| :--- | :--- |
| **ID Rencana** | `PLAN_20261213_SSH_PORT_AND_AUTOBAN` |
| **Tanggal** | `2026-12-13` |
| **Proyek** | CPanelRust (`/Users/cakiphin/projects/CPanelRust`) |
| **Severity** | `P1` (Hardening Keamanan SSH & IPS Otomatis) |
| **Status** | `APPROVED` |
| **Specialist Estafet** | `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |

---

## 1. Akar Kebutuhan & Desain Keamanan

1. **Custom Port SSH Anti-Lockout (Ubuntu 24.04/26.04 `ssh.socket`):**
   - VPS menjalankan `ssh.socket` aktif (systemd socket activation). Perubahan port SSH wajib menyinkronkan `/etc/ssh/sshd_config.d/95-cpanelrust-port.conf` **dan** `/etc/systemd/system/ssh.socket.d/95-cpanelrust-port.conf`.
   - Protokol 5-langkah anti-lockout: (1) Validasi port (`22` atau `1024..=65535`, blokir port sistem `80,443,3306,5432,8080,51820`), (2) Buka `ufw limit <new_port>/tcp` DULU, (3) Tulis config + validasi `sshd -t` + `daemon-reload` + restart `ssh.socket`/`ssh`, (4) Verifikasi `ss -tlnH "sport = :<new_port>"` — rollback otomatis bila gagal, (5) Hapus rule UFW port lama hanya setelah port baru terbukti LISTEN.
2. **Auto-Blokir IP Otomatis (ON/OFF Terpisah):**
   - **Login Form Panel (`auto_ban_login`):** Melacak kegagalan login per verified client IP (`X-Real-IP`, rolling window 10 menit), otomatis memblokir ke `ips_banned_ips` (`source = "auto_login"`) + sync UFW/Nginx bila mencapai `login_fail_threshold`.
   - **Brute-Force SSH (`auto_ban_ssh`):** Background worker (tiap 2 menit) membaca `top_ssh_attackers` dari `agentd`, otomatis memblokir IP dengan `fail_count >= ssh_fail_threshold` (`source = "auto_ssh"`) + auto-unban IP yang `expires_at <= now()`.
   - **Anti-Self-Ban:** Seluruh IP kandidat wajib lolos `domain::host_sec::is_safe_public_ban_ip` (melindungi localhost, LAN, dan 15 IPv4 + 7 IPv6 Cloudflare Edge).

---

## 2. Strict In-Scope File Whitelist (16 File)
1. `docs/plans/PLAN_20261213_SSH_PORT_AND_AUTOBAN.md` *(NEW)*
2. `crates/db/migrations/0015_ssh_port_and_autoban.sql` *(NEW)*
3. `crates/db/src/security.rs` *(EDIT)*
4. `crates/proto/proto/agent.proto` *(EDIT)*
5. `crates/sys-os/src/security_suite.rs` *(EDIT)*
6. `apps/agentd/src/service.rs` *(EDIT)*
7. `apps/panel-api/src/agent_client.rs` *(EDIT)*
8. `apps/panel-api/src/security_suite.rs` *(EDIT)*
9. `apps/panel-api/src/auth.rs` *(EDIT)*
10. `apps/panel-api/src/worker.rs` *(EDIT)*
11. `apps/panel-api/src/main.rs` *(EDIT)*
12. `frontend/src/api.ts` *(EDIT)*
13. `frontend/src/components/SecurityAutoBanCard.tsx` *(NEW)*
14. `frontend/src/components/WafIpsTab.tsx` *(EDIT)*
15. `frontend/src/pages/FirewallSshPage.tsx` *(EDIT)*
16. `docs/fixes/FIX_20261213_SSH_PORT_AND_AUTOBAN.md` *(NEW)*

**Out-of-Scope:** Sites, Databases, Backups R2, Docker, Alerts; port SSH live VPS tetap `22` saat deploy.
