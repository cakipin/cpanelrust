# 07 — Test Strategy & Quality Plan

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Test Plan  

---

## 1. Strategi & Level Pengujian

Pengujian mencakup *happy path*, *negative security tests*, *failure/chaos recovery*, dan *upgrade compatibility* pada lingkungan uji Ubuntu 22.04/24.04 LTS dan Debian 12 (`x86_64`, `arm64`):
- **Unit & Component:** Aturan domain, RBAC, Compose validator, template renderer, job state transitions.
- **Integration & E2E:** API↔Agent UDS, Docker `bollard`, Nginx/PHP-FPM, ACME/DNS-01, Firewall/SSH, Backup/Restore.
- **Security Suite (`SEC-T01`–`SEC-T11`):** Wajib lulus 100% sebagai release gate.
- **Failure Injection (`REL-01`–`REL-10`):** Simulasi crash API/Agent, disk penuh, proxy reload gagal, S3 timeout.
- **Performance & Upgrade:** Profil RAM idle (`< 80 MB` target core API+Agent), p95 latency, dan uji upgrade dari rilis sebelumnya.

---

## 2. Matriks Pengujian Fungsional (Termasuk Tambahan v2.1)

| Area | Positive Tests | Negative Tests |
|---|---|---|
| **Auth & PAT** | Login, 2FA, logout, Scoped PAT | Brute force, revoked session/PAT, CSRF, scope escalation. |
| **RBAC & Tenant** | Role akses sesuai matriks | Cross-tenant IDOR di URL/body/logs/backup. |
| **Web, SSL & DNS-01** | Provision site, HTTP-01 & DNS-01 Wildcard | Invalid domain, `nginx -t` error, DNS token salah, key permission leak. |
| **Database, File & Cron** | Create DB, upload/extract, cron tenant | Privilege escalation, path traversal, symlink escape, archive bomb, cron root. |
| **Firewall & SSH** *(v2.1)* | Allow/deny port, tambah SSH key, ubah port | Blokir port SSH aktif (ditolak safeguard), `sshd_config` korup (`sshd -t` gagal). |
| **Docker & Compose** | Deploy stack, loopback bind + reverse proxy, logs | `privileged`, host mount, `docker.sock` mount, publish `0.0.0.0` (ditolak). |
| **Git Webhook** *(v2.1)* | Valid HMAC push trigger deploy via UID tenant | Signature HMAC palsu (`401`), branch salah, symlink berbahaya di repo. |
| **Alerting** *(v2.1)* | Trigger disk > 85% / SSL < 14 hari ke Telegram/Webhook | Target URL mengarah ke `127.0.0.1` atau `169.254.169.254` (diblokir SSRF Guard). |
| **Backup & Restore** | Local/S3 backup + Panel State Backup + restore drill | Checksum mismatch, archive traversal, overwrite tanpa konfirmasi. |

---

## 3. Katalog Pengujian Keamanan (`SEC-T01` – `SEC-T11`)

- **SEC-T01 (API Non-Root):** Verifikasi UID `panel-api` bukan root dan gagal mengakses `/var/run/docker.sock` atau `/etc/nginx`.
- **SEC-T02 (Agent UDS Peer Auth):** Proses non-`rustpanel` ditolak oleh `SO_PEERCRED` saat menyambung ke `agentd.sock`.
- **SEC-T03 (Cross-Tenant IDOR):** Tenant A gagal membaca/mengubah resource, log, atau backup milik Tenant B.
- **SEC-T04 (Path Traversal & Archive Bomb):** Uji `../`, URL-encoded path, dan zip-slip pada File Manager & Restore.
- **SEC-T05 (Docker Policy Abuse):** Compose dengan `privileged: true`, host PID/net, `/var/run/docker.sock`, atau bind `/` wajib ditolak `REJECTED_POLICY`.
- **SEC-T06 (Command Injection):** Metacharacter shell pada domain, cron, nama file, dan argumen tidak memicu eksekusi shell.
- **SEC-T07 (Secret Leakage):** Canary secret pada DB, `.env`, DNS token, S3, dan webhook tidak muncul di response, log, atau audit.
- **SEC-T08 (Session & CSRF):** Verifikasi flag cookie, expiry, revoke, dan validasi CSRF token/origin.
- **SEC-T09 *(Baru v2.1)* — Docker `iptables` Firewall Bypass:** Pengujian memverifikasi kontainer tenant yang mencoba publish port ke `0.0.0.0` ditolak Agent, dan port internal kontainer tidak dapat diakses langsung dari IP eksternal host di luar `proxy-mgr`.
- **SEC-T10 *(Baru v2.1)* — Git Webhook HMAC Spoofing & Alerting SSRF:** Request webhook dengan HMAC invalid/expired ditolak `401`; URL notifikasi ke IP privat/loopback/link-local (`169.254.169.254`) atau DNS rebinding diblokir SSRF Guard sebelum koneksi terbuka.
- **SEC-T11 *(Baru v2.1)* — Privilege Drop & Symlink Race di `agentd`:** Simulasi symlink mengarah ke `/etc/shadow` atau `/root/.ssh` di dalam direktori tenant saat File Manager atau `git pull` berjalan gagal total karena worker berjalan sebagai UID/GID tenant.

---

## 4. Pengujian Reliabilitas (`REL-01` – `REL-10`)

| ID | Fault Injection | Ekspektasi Sistem |
|---|---|---|
| **REL-01 / 02** | Restart/kill `panel-api` saat job queued/running | Status job bertahan di DB; job running masuk rekonsiliasi. |
| **REL-03** | Kill `agentd` di tengah operasi | Job tidak pernah ditandai sukses palsu; masuk `needs_reconciliation`. |
| **REL-04 / 05** | Docker daemon atau DB tidak tersedia | Readiness melaporkan degraded; job retry/failed aman. |
| **REL-06** | Disk penuh saat menulis konfigurasi | Konfigurasi aktif tidak korup berkat atomic write. |
| **REL-07** | S3 timeout saat upload backup | Status backup gagal, tidak pernah menjadi `verified`. |
| **REL-08** | Worker pemilik resource lock crash | Lock pulih otomatis setelah lease expiry. |
| **REL-09** | `nginx -t` atau `sshd -t` gagal | Konfigurasi aktif sebelumnya tetap berjalan tanpa downtime. |
| **REL-10** | Restore terhenti di tengah proses | Status target tercatat jelas dengan instruksi pemulihan. |

---

## 5. CI Quality Gates & Release Gate v1.0

- **PR Gate:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, frontend typecheck/build, `cargo audit`, secret scan, dan migration test.
- **Release Gate v1.0:** Nol cacat P0 terbuka, `SEC-T01`–`SEC-T11` dan `REL-01`–`REL-10` lulus, restore drill nyata lulus, benchmark RAM reproducible tersedia, dan upgrade test lulus.
