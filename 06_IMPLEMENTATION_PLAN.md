# 06 — Implementation Plan, Epics & Backlog

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Execution Plan  

---

## 1. Aturan Delivery & Urutan Ketergantungan

- Target utama adalah **v1.0 Single-Node** yang stabil, aman, dan teruji; Multi-Node (Fase 5) dan Kubernetes/K3s (Fase 6) dikerjakan pasca-v1.0.
- Mulai dengan **Lean Monorepo 9 crate inti (ADR-019)**; dilarang membuat crate kosong prematur.
- Setiap perubahan pada batas keamanan (Agent, Docker, Firewall, SSH, Privilege Drop) wajib menyertakan uji negatif (`SEC-T*`).

```text
Phase 0 (Baseline, ADR P0, 9-Crate Skeleton & CI)
  -> Phase 1 (Auth/RBAC, UDS Agent Gateway, Job Engine, Audit & Telemetry)
    -> Phase 2 (Web Hosting, PHP-FPM, ACME+DNS-01, DB, File/Cron, Firewall & SSH)
      -> Phase 3 (Docker/Compose Anti-Bypass, Logs/Terminal, Git Webhook Auto-Deploy)
        -> Phase 4 (Verified Backup, Alerting Anti-SSRF, Scoped PAT, Self-Update -> v1.0)
          -> Phase 5 (Remote Agent, mTLS, PostgreSQL Multi-Node)
            -> Phase 6 (K3s Bootstrap --disable=traefik, kube-rs RBAC)
```

---

## 2. Phase 0 — Architecture, Security Baseline & Skeleton
- **EPIC-000:** Simpan paket dokumentasi v2.1 (`PRD_RustPanel_v2.1.md` + `01`–`10`) sebagai baseline repository.
- **EPIC-001:** Finalisasi ADR P0 (`ADR-001` s.d. `ADR-019` yang relevan v1.0).
- **EPIC-002:** Setup Cargo Workspace 9 crate inti (`panel-api`, `agentd`, `panel-cli`, `proto`, `domain`, `db`, `sys-os`, `proxy-mgr`, `docker-engine`, `backup-engine`, `templates`), frontend React/Vite/Tailwind, dan CI quality gates (`fmt`, `clippy`, `test`, dependency & secret scan).

## 3. Phase 1 — Core Platform & Agent Boundary
- **EPIC-101:** Domain model & repository SQLx (PostgreSQL + AES-256-GCM secrets store).
- **EPIC-102:** Auth Argon2id, session cookie + CSRF, admin TOTP 2FA, RBAC + resource ownership check.
- **EPIC-103:** UDS gRPC transport (`SO_PEERCRED`), Agent Security Gateway, allowlist validator, no-shell executor, systemd unit hardening.
- **EPIC-104:** Persisted Job Engine (`queued`→`running`→`retry_wait`/`needs_reconciliation`), idempotency key, resource lock, crash recovery.
- **EPIC-105:** Structured logging + secret redaction, AuditEvent append-only, heartbeat & host telemetry (`sysinfo`).

## 4. Phase 2 — Web Hosting & Host Security
- **EPIC-201:** Tenant & Site provisioning (UID/GID, `cgroup v2` slice, document root isolation).
- **EPIC-202:** `proxy-mgr` (Nginx default + MiniJinja), atomic write + `nginx -t`, multi-versi PHP-FPM pool terpisah.
- **EPIC-203:** ACME SSL HTTP-01 + **DNS Provider API (Cloudflare) & DNS-01 Wildcard SSL** + auto-renewal monitor.
- **EPIC-204:** Database manager (MariaDB/PostgreSQL), File Manager dengan **privilege drop UID/GID** & anti archive-bomb, Cron sebagai UID tenant.
- **EPIC-205 *(Baru v2.1)*:** **Host Firewall (`nftables`/`ufw`) & SSH Manager** dengan Anti-Lockout Safeguard, validasi `sshd -t`, dan integrasi brute-force ban list.

## 5. Phase 3 — Docker, Compose & Git Auto-Deploy
- **EPIC-301:** `docker-engine` (`bollard` eksklusif di Agent), container lifecycle, image & private registry credentials terenkripsi.
- **EPIC-302:** Compose Policy Validator (default-deny `privileged`, host namespace, socket mount) + **Anti-Bypass Firewall Guard** (wajib bind `127.0.0.1`/internal network) + auto reverse proxy.
- **EPIC-303:** Container logs streaming (redacted), container metrics, Web Terminal berizin khusus + idle timeout + audit.
- **EPIC-304 *(Baru v2.1)*:** **Git Webhook Auto-Deploy** (verifikasi HMAC-SHA256 + `git pull`/build via **privilege drop UID/GID tenant**).

## 6. Phase 4 — Backup, Alerting, Self-Update & v1.0 Release
- **EPIC-401:** Backup & Restore terverifikasi (manifest + SHA-256, Lokal & S3, consistent DB dump, **Panel State Backup**, restore drill).
- **EPIC-402 *(Baru v2.1)*:** **Alerting & Notification Channels** (Webhook, Telegram, Discord, Slack, SMTP dengan **SSRF Guard**) + **Scoped PAT** untuk Public API `/api/v1`.
- **EPIC-403:** Installer preflight, **Panel Self-Update** (checksum/signature + atomic swap), retensi data otomatis, App Catalog dasar.
- **EPIC-404:** Full security suite (`SEC-T01`–`SEC-T11`), failure injection (`REL-01`–`REL-10`), benchmark RAM, compatibility matrix, runbook & Release Gate v1.0.

## 7. Pasca-v1.0 (Phase 5 & Phase 6)
- **EPIC-501 (Phase 5 — Multi-Node):** Remote agent enrollment, gRPC mTLS, cert rotation/revocation, migrasi PostgreSQL multi-node, remote job recovery.
- **EPIC-601 (Phase 6 — Kubernetes/K3s):** K3s bootstrap (**`--disable=traefik`** untuk node hybrid atau dedicated node role sesuai `ADR-018`), `k8s-engine` (`kube-rs`) dengan RBAC minimum, namespace/NetworkPolicy tenant, rolling update & Helm.

---

## 8. Aturan Eksekusi Coding Agent

1. Baca `PRD_RustPanel_v2.1.md`, `02_ARCHITECTURE_DESIGN.md`, dan `03_SECURITY_THREAT_MODEL.md` sebelum mulai coding.
2. Jangan pernah mengimpor crate OS/Docker di `apps/panel-api` atau membuat shell executor bebas di `apps/agentd`.
3. Kerjakan hanya ruang lingkup epic/issue aktif; tulis unit/integration/security test bersamaan dengan implementasi.
4. Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace` sebelum menandai selesai.
5. Jangan menggunakan mock untuk menyembunyikan kegagalan keamanan atau melewatkan uji negatif.
