# 05 — API & Agent Contract Design

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0  

---

## 1. Konvensi REST API (`/api/v1`)

- **Transport:** HTTPS wajib untuk seluruh akses browser, CLI, dan PAT.
- **Format Wire:** JSON `snake_case`, seluruh response menyertakan `meta.request_id`.
- **Operasi Async:** Setiap mutasi ke host mengembalikan HTTP `202 Accepted` berisi `job_id` dan `status_url`, serta mewajibkan header `Idempotency-Key` pada endpoint create/deploy/restore.
- **Error Schema Aman:** `{ "error": { "code", "message", "details", "request_id" } }` tanpa stack trace, path host, atau secret.
- **Autentikasi:** Session cookie (`HttpOnly`, `Secure`, `SameSite`, CSRF header) untuk browser, `Authorization: Bearer <pat>` untuk Scoped PAT, dan `X-Hub-Signature-256` / HMAC header untuk Git Webhook.

---

## 2. Peta Resource REST API (v2.1)

| Area | Endpoint | Perilaku | Izin Minimum |
|---|---|---|---|
| **Auth & PAT** | `POST /api/v1/auth/login`, `/logout`, `/2fa/verify` | Sesi & TOTP 2FA | Public / Authenticated |
| **Scoped PAT** *(v2.1)* | `GET/POST/DELETE /api/v1/api-tokens` | Buat/cabut token berbatas scope | `token.manage` |
| **Tenants** | `GET/POST /api/v1/tenants`, `/{id}/members` | Kelola tenant & keanggotaan | `tenant.manage` |
| **Hosts** | `GET /api/v1/hosts`, `/{id}/metrics` | Inventaris host & telemetry | `host.read` |
| **Firewall** *(v2.1)* | `GET/POST/DELETE /api/v1/hosts/{id}/firewall-rules` | Sync aturan `nftables`/`ufw` (async) | `host.firewall.manage` |
| **SSH Access** *(v2.1)* | `GET/PATCH /api/v1/hosts/{id}/ssh-config`, `/ssh-keys` | Kelola SSH keys & port (async) | `host.ssh.manage` |
| **DNS Providers** *(v2.1)* | `GET/POST/DELETE /api/v1/dns-providers` | Integrasi Cloudflare/DNS API | `dns.manage` |
| **Sites & SSL** | `GET/POST /api/v1/sites`, `/{id}/certificate/issue` | Provision site & ACME HTTP-01/DNS-01 | `site.manage` / `ssl.issue` |
| **Databases** | `GET/POST /api/v1/databases`, `/{id}/reset-password` | Kelola DB & rotasi kredensial | `database.manage` |
| **Files & Cron** | `GET/POST /api/v1/sites/{id}/files`, `/crons` | Operasi file (`privilege drop`) & cron | `site.file.manage` |
| **Docker** | `GET/POST /api/v1/container-projects`, `/{id}/deploy` | Deploy Compose tervalidasi (async) | `container.deploy` |
| **Git Webhook** *(v2.1)* | `GET/POST /api/v1/git-triggers`, `POST /api/v1/webhooks/git/{id}` | Konfigurasi & trigger HMAC auto-deploy | `deploy.manage` / HMAC |
| **Alerting** *(v2.1)* | `GET/POST /api/v1/alert-rules`, `/notification-channels` | Threshold & kanal notifikasi | `alert.manage` |
| **Backup** | `POST /api/v1/backups`, `/{id}/restore` | Backup terverifikasi & restore | `backup.create` / `restore` |
| **Jobs & Audit** | `GET /api/v1/jobs/{id}`, `GET /api/v1/audit-events` | Status job & jejak audit | `job.read` / `audit.read` |
| **Streaming** | `WS /api/v1/ws/logs`, `WS /api/v1/ws/terminal/{session_id}` | Live logs & web terminal teraudit | `log.read` / `terminal.open` |

---

## 3. Kontrak RPC Control Plane ↔ Agent (`crates/proto`)

### 3.1 Transport & Envelope
- **Single-Node (v1.0):** gRPC melalui Unix Domain Socket (`/run/rustpanel/agentd.sock`, mode `0660`, verifikasi `SO_PEERCRED`).
- **Multi-Node (Fase 5):** gRPC over TLS 1.3 dengan mTLS, rotasi sertifikat, dan validasi `host_id`.
- **Envelope Wajib:** `protocol_version`, `request_id`, `job_id`, `correlation_id`, `host_id`, `tenant_id`, `idempotency_key`, `deadline_unix_ms`, dan typed payload.

### 3.2 Katalog Operasi Allowlist Agent (v2.1)

| RPC Method | Fungsi Utama | Kebijakan Keamanan Agent |
|---|---|---|
| `GetAgentInfo` | Versi binary, protocol min/max, capability | Read-only; tanpa secret host |
| `GetHostMetrics` | CPU, RAM, disk, inode, systemd & container status | Bounded payload |
| `ProvisionTenant` | Buat UID/GID Linux, direktori root, `cgroup v2` slice | Validasi batas kuota & nama |
| `ProvisionSite` / `UpdateSite` / `DeleteSite` | Vhost Nginx/Caddy, PHP-FPM pool | Atomic write + `nginx -t` wajib |
| `IssueCertificate` | ACME HTTP-01 dan **DNS-01 Wildcard** | Private key `0600`; token DNS tidak masuk log |
| `CreateDatabase` / `ResetDbPassword` | Operasi MariaDB/PostgreSQL | Minimum privilege per database |
| `FileOperation` | List, upload, extract, rename, delete, chmod | **Privilege drop UID/GID tenant** + anti-symlink |
| `ManageCron` | Sync crontab milik tenant | Eksekusi sebagai UID tenant |
| `SyncFirewallRules` *(Baru v2.1)* | Terapkan aturan `nftables`/`ufw` | **Anti-Lockout Safeguard** (port SSH & panel dilindungi) |
| `ManageSshAccess` *(Baru v2.1)* | Kelola `authorized_keys` & `sshd_config` | Wajib lolos `sshd -t` sebelum reload |
| `DeployCompose` | Apply Compose stack via `bollard` | Default-deny privileged/host mount; **wajib bind `127.0.0.1`/internal net** |
| `ContainerAction` | Start, stop, restart, remove container | Cek ownership label tenant |
| `RunGitDeploy` *(Baru v2.1)* | `git pull` & trigger reload/redeploy | **Privilege drop UID/GID tenant** + timeout ketat |
| `StreamContainerLogs` / `OpenContainerExec` | Stream log & PTY terbatas | Session expiry, redaction, audit wajib |
| `CreateBackup` / `RestoreBackup` | Backup konsisten + SHA-256 + restore staging | Verifikasi manifest & anti archive-traversal |
| `InspectResource` / `ReconcileResource` | Baca actual state & koreksi drift | Read-only / policy-gated |

**Larangan Mutlak:** Tidak ada RPC `ExecuteCommand`, `RunShell`, `ProxyDockerRequest`, atau `WriteArbitraryFile`.

### 3.3 Kode Hasil Terstruktur Agent
`SUCCEEDED`, `REJECTED_POLICY`, `INVALID_ARGUMENT`, `UNAVAILABLE`, `DEADLINE_EXCEEDED`, `PARTIAL`, `NEEDS_RECONCILIATION`, `FAILED`.

---

## 4. Aturan Streaming & WebSocket
- Otorisasi diverifikasi sebelum upgrade WebSocket; token dilarang diletakkan pada query string URL.
- Web Terminal dibatasi jumlah sesi konkuren per user, memiliki *idle timeout* (default 15 menit), dan mencatat event mulai/selesai pada `audit_events`.
