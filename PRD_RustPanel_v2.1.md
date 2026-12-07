# RustPanel — Product Requirements Document

## Unified Production-Grade Engineering Baseline

**Versi:** 2.1 (Unified Engineering Baseline)  
**Status:** Disetujui sebagai Baseline Phase 0  
**Basis:** Penggabungan PRD RustPanel v2.0 + Audit Operasional & Keamanan Lapangan  
**Tanggal:** 6 Desember 2026  
**Target Platform Awal:** Ubuntu Server 22.04/24.04 LTS dan Debian 12 (`x86_64`, `arm64`)  
**Bahasa Implementasi Utama:** Rust  
**Jenis Dokumen:** Product Requirements Document (PRD) + Persyaratan Engineering Tingkat Produk  

---

## 0. Cara Membaca Dokumen

Dokumen ini menjadi *single source of truth* (sumber kebenaran tunggal) untuk RustPanel sebagai panel kontrol hosting hybrid berbasis Rust: web hosting tradisional, Docker/Compose, keamanan host operasional, serta jalur ekspansi multi-node dan Kubernetes/K3s pasca-v1.0.

Dokumen ini bukan bukti sertifikasi keamanan formal. Semua kontrol keamanan, isolasi, dan reliabilitas wajib dibuktikan melalui implementasi, pengujian otomatis, review kode, dan uji operasi pada sistem target.

### 0.1 Konvensi Prioritas

| Prioritas | Arti |
|---|---|
| **P0 — Wajib** | Penghalang rilis. Fitur atau kontrol harus tersedia dan lulus pengujian sebelum milestone terkait dinyatakan selesai. |
| **P1 — Penting** | Dibutuhkan untuk kualitas produksi; dapat dijadwalkan setelah jalur kritis P0. |
| **P2 — Lanjutan** | Peningkatan operasional yang tidak menghalangi rilis awal. |

### 0.2 Konvensi Persyaratan

- **MUST / WAJIB:** Persyaratan normatif yang harus dipenuhi.
- **SHOULD / SEBAIKNYA:** Rekomendasi kuat; penyimpangan memerlukan alasan teknis tertulis via ADR.
- **MAY / OPSIONAL:** Pilihan implementasi.

---

# 1. Ringkasan Produk

## 1.1 Visi

RustPanel adalah panel kontrol hosting hybrid berbasis Rust yang ringan, aman secara memori, modular, dan dapat berkembang dari pengelolaan satu server (*single-node*) menjadi banyak server (*multi-node*). Produk menyatukan:

1. **Web Hosting Tradisional:** Domain, reverse proxy (Nginx/Caddy), PHP-FPM multi-versi, database (MariaDB/MySQL & PostgreSQL), SSL (HTTP-01 & DNS-01 Wildcard), file manager, cron, dan backup terverifikasi.
2. **Aplikasi Kontainer:** Docker Engine API (`bollard`), Docker Compose, image, volume, network terisolasi, live logs, web terminal, dan Git Webhook Auto-Deploy.
3. **Keamanan & Operasional Host:** Firewall (`nftables`/`ufw`) anti-bypass Docker, SSH Key/Access Manager, sistem Alerting/Notifikasi, serta Scoped API Tokens (PAT).
4. **Ekspansi Lanjutan (Pasca-v1.0):** Multi-node via gRPC mTLS dan orkestrasi Kubernetes/K3s (`kube-rs`).

## 1.2 Masalah yang Diselesaikan

Panel hosting tradisional sering memiliki konsumsi resource tinggi, biaya lisensi mahal, dan dukungan kontainer terbatas. Sebaliknya, platform PaaS berbasis Docker modern umumnya tidak menyediakan isolasi akun Linux per situs, PHP-FPM pool terpisah, file manager, maupun pengelolaan hosting klasik. RustPanel menyatukan keduanya di atas fondasi Rust yang efisien dan aman.

## 1.3 Bukan Sasaran Rilis v1.0 (Explicit Out-of-Scope)

Hal berikut **secara eksplisit tidak termasuk** dalam cakupan v1.0:

- **Full Mail Server:** Postfix, Dovecot, Rspamd, Webmail (v1.0 hanya mendukung SMTP Relay untuk email sistem/notifikasi).
- **Billing & Payment Gateway:** Penagihan otomatis, invoicing, dan payment gateway (integrasi eksternal dilakukan melalui Public API & Scoped PAT).
- **Authoritative Local DNS Server:** BIND/PowerDNS lokal (v1.0 menggunakan integrasi API penyedia DNS eksternal seperti Cloudflare).
- **Kubernetes/K3s & Helm:** Dijadwalkan pada Fase 6 (pasca-v1.0).
- **High Availability Control Plane & Federasi Multi-Cluster.**
- **Live Migration Kontainer Antar-Host & Marketplace Publik Pihak Ketiga.**

## 1.4 Target Pengguna

| Pengguna | Kebutuhan Utama |
|---|---|
| **System Administrator / DevOps** | Mengelola VPS, firewall, SSH, layanan sistem, kontainer, backup, dan alerting dengan jejak RAM minimal. |
| **Developer / Agensi** | Menjalankan website klien (WordPress/Laravel) berdampingan dengan microservice Docker dan Git Auto-Deploy. |
| **Penyedia Hosting / Reseller** | Mengelola tenant, kuota resource, isolasi keamanan, dan integrasi API ke sistem billing eksternal. |
| **Pemilik Website (Tenant User)** | Mengelola situs, file, database, SSL, dan backup tanpa akses root. |

## 1.5 Prinsip Produk

1. **Least Privilege:** Control plane berjalan non-root; hanya Agent yang memegang hak eksekusi sistem.
2. **Secure by Default:** Default deny pada operasi Docker berbahaya, akses firewall, dan izin API.
3. **Explicit Typed Operations:** Tidak ada endpoint remote shell generik pada Agent.
4. **Desired State + Reconciliation:** Kondisi aktual host diselaraskan dengan konfigurasi target.
5. **Fail Safely:** Konfigurasi aktif tidak pernah tertimpa oleh konfigurasi tidak valid; kegagalan tercatat jelas.
6. **Lean Modular Monolith First:** Mulai dengan 9 crate inti yang bersih di v1.0; hindari over-engineering microservices maupun pecahan crate prematur.

---

# 2. Ruang Lingkup dan Target Rilis

| Rilis | Ruang Lingkup |
|---|---|
| **v0.1 — Foundation** | Lean Cargo Workspace (9 crates), domain model, auth/RBAC, UDS Agent Policy Gateway, persisted job engine, audit, telemetry dasar. |
| **v0.2 — Web Hosting & Host Security** | Site/domain, Nginx/Caddy, PHP-FPM, ACME SSL + DNS-01 Wildcard, database, file manager (`privilege drop`), cron, Firewall/SSH Manager. |
| **v0.3 — Container & CI/CD** | Docker lifecycle, Compose policy + anti-bypass firewall (`127.0.0.1`/internal bind), resource limit, logs, web terminal, Git Auto-Deploy Webhook. |
| **v0.9 — Release Candidate** | Backup/restore terverifikasi, Alerting/Notifikasi, Scoped PAT, Panel Self-Update & State Backup, installer, security hardening, test suite. |
| **v1.0 — Stable Single Node** | Web hosting + Docker + Host Security single-node yang lulus seluruh Gate Rilis v1.0. |
| **v1.1+ — Remote Agents (Fase 5)** | Registrasi host remote, mTLS, rotasi/revokasi sertifikat, multi-node PostgreSQL. |
| **v1.5 — Kubernetes/K3s (Fase 6)** | Bootstrap K3s (`--disable=traefik` atau dedicated node), RBAC minimum via `kube-rs`, workload & Helm. |

---

# 3. Arsitektur Produk & Keputusan Kunci (Locked Baseline v2.1)

## 3.1 Komponen Utama

1. **Control Plane (`rustpanel-api`):** Berjalan sebagai user non-root `rustpanel`. Menangani REST API `/api/v1`, WebSocket/SSE, Auth/RBAC, Job Engine, Alert Dispatcher, Git Webhook verifier, dan Embedded Web UI (`rust-embed`). Dilarang mengakses Docker socket atau shell OS.
2. **Host Agent (`rustpanel-agentd`):** Daemon privileged yang mendengarkan Unix Domain Socket (lokal) atau gRPC mTLS (remote). Bertindak sebagai **Agent Security Gateway** dengan allowlist operasi bertipe, validasi parameter, proteksi replay, dan *privilege drop* UID/GID saat menyentuh file tenant.
3. **State & Job Store:** Menyimpan entitas domain, desired state, job state machine, audit log, dan secrets terenkripsi.

## 3.2 Keputusan Arsitektur Terkunci untuk v1.0

- **Database Strategy (ADR-001 — Accepted):** PostgreSQL dikunci untuk state panel sejak v1.0 (lokal via paket OS, role hak minimum, `scram-sha-256`, backup `pg_dump`). SQLite ditolak. Semua query melewati repository SQLx.
- **Secrets Encryption (ADR-007 — Accepted):** Envelope encryption menggunakan **AES-256-GCM** dengan *master key* tersimpan terpisah di luar file database (izin POSIX `0600`).
- **Default Reverse Proxy & Template (ADR-008 & ADR-009 — Accepted):** Caddy atau Nginx via adapter `proxy-mgr` (default instalasi v1.0: **Nginx** untuk kompatibilitas ekosistem hosting tradisional, dengan adapter Caddy tersedia) dan **MiniJinja** sebagai template engine tunggal.
- **Docker Firewall Anti-Bypass (ADR-017 — Accepted):** Kontainer tenant dilarang mengekspos port langsung ke `0.0.0.0`. Wajib bind ke `127.0.0.1` atau Docker *internal network*, lalu terekspos ke publik secara eksklusif melalui `proxy-mgr`.
- **Resolusi Konflik Port 80/443 K3s (ADR-018 — Accepted untuk Fase 6):** Bootstrap K3s pada node hybrid WAJIB menggunakan flag `--disable=traefik` agar `proxy-mgr` host tetap menjadi satu-satunya *edge router* di port 80/443, **atau** memisahkan peran node menjadi *Dedicated K3s Node*.
- **Lean Monorepo (ADR-019 — Accepted):** Fase v1.0 menggunakan **9 crate inti** + 3 binary apps agar gesit tanpa boilerplate berlebihan.

---

# 4. Persyaratan Fungsional

## 4.1 Identitas, Autentikasi, dan Sesi (`AUTH`)
- **AUTH-001 (P0):** Login dengan password hashing kuat (Argon2id); tidak pernah disimpan plaintext.
- **AUTH-002 (P0):** Session cookie `HttpOnly`, `Secure`, `SameSite=Lax/Strict` dengan perlindungan CSRF/origin dan pencabutan sesi.
- **AUTH-003 (P0):** TOTP 2FA wajib untuk akun System Admin dan tersedia untuk seluruh pengguna.
- **AUTH-004 (P0):** Rate limiting dan proteksi brute-force tanpa membocorkan eksistensi username.
- **AUTH-005 (P1):** Recovery codes sekali pakai (disimpan hashed) dan alur pemulihan akun.
- **AUTH-006 (P0):** Logout dan pencabutan sesi aktif secara instan.

## 4.2 Otorisasi, RBAC, dan Tenant (`IAM`)
- **IAM-001 (P0):** Role minimum: `System Admin`, `Reseller`, `Tenant Admin`, `Tenant Member`.
- **IAM-002 (P0):** Otorisasi diverifikasi pada level resource dan kepemilikan tenant (anti-IDOR).
- **IAM-003 (P0):** Setiap resource tenant memiliki `tenant_id` eksplisit di lapisan service dan query.
- **IAM-004 (P0):** Agent memverifikasi scope host, identitas pemanggil, dan allowlist sebelum eksekusi.
- **IAM-005 (P1):** Kuota tenant (disk, jumlah site, database, container, CPU, RAM) diperiksa sebelum provisioning.

## 4.3 Audit & Telemetry Host (`AUD`, `HOST`)
- **AUD-001..005 (P0/P1):** Seluruh aksi sensitif (login, role, firewall, SSH, deploy, backup/restore, terminal) dicatat append-only dengan `actor`, `tenant`, `action`, `resource`, `timestamp UTC`, `outcome`, dan `correlation_id`. Secret wajib di-redact.
- **HOST-001..005 (P0/P1):** Pemantauan real-time CPU, RAM, disk, inode, load, network, uptime, status `systemd` & container, dengan timestamp freshness dan deteksi disk kritis.

## 4.4 Web Hosting, Domain, Runtime & SSL (`WEB`, `SSL`, `DNS`)
- **WEB-001..010 (P0/P1):** Manajemen lifecycle site, UID/GID khusus per site/tenant, Nginx/Caddy atomic config write + validasi sintaks (`nginx -t`) sebelum reload, PHP-FPM multi-versi dengan pool & Unix socket terisolasi, dukungan reverse proxy Node.js/Python, validasi domain, dan custom document root.
- **SSL-001..005 (P0/P1):** Otomatisasi ACME (Let's Encrypt) HTTP-01, monitoring masa berlaku & kegagalan renewal, proteksi private key (`0600`), serta unggah custom certificate tervalidasi.
- **DNS-001 (P1):** Integrasi API penyedia DNS eksternal (Cloudflare sebagai prioritas v1.0, extensible ke Route53/DigitalOcean) dengan token terenkripsi.
- **DNS-002 (P1):** Dukungan penerbitan dan pembaruan **Wildcard SSL (`*.domain.com`)** menggunakan ACME **DNS-01 challenge**.
- **DNS-003 (P2):** Pengelolaan dasar record A/AAAA/CNAME/TXT pada provider DNS terhubung.

## 4.5 Database, File Manager & Cron (`DBM`, `FILE`, `CRON`)
- **DBM-001..005 (P0/P1):** Pembuatan/penghapusan database & user MariaDB/MySQL dan PostgreSQL dengan privilege minimum per tenant; password hanya tampil saat pembuatan/reset dan tercatat audit.
- **FILE-001..004 (P0/P1):** File manager web dibatasi pada root direktori tenant; `agentd` WAJIB melakukan **privilege drop ke UID/GID tenant** sebelum membuka/menulis/mengekstrak file untuk mencegah symlink escape & path traversal; batas ukuran upload dan anti archive-bomb.
- **CRON-001..003 (P0/P1):** Cron dieksekusi sebagai UID tenant (bukan root), input divalidasi ketat, dan hasil eksekusi terisolasi.

## 4.6 Host Firewall & SSH Security Manager (`FW`)
- **FW-001 (P0):** Manajemen aturan firewall host (`nftables`/`ufw`) melalui Agent secara atomic, mencakup port allow/deny, protokol TCP/UDP, dan pembatasan IP sumber.
- **FW-002 (P0):** **Anti-Lockout Safeguard:** Agent menolak aturan yang memblokir port SSH aktif atau port panel sebelum ada aturan pengganti tervalidasi.
- **FW-003 (P0):** Manajemen SSH Key (`authorized_keys`), ubah port SSH, dan toggle *disable password authentication* dengan validasi wajib `sshd -t` sebelum reload `sshd`.
- **FW-004 (P0):** Perlindungan brute-force login SSH & panel (integrasi Fail2ban/nftables ban list) serta pencegahan bypass `iptables` oleh Docker.

## 4.7 Docker, Compose & CI/CD Webhook (`DCK`, `CICD`)
- **DCK-001..002 (P0):** Akses `/var/run/docker.sock` eksklusif milik `rustpanel-agentd` via `bollard`; dilarang ada proxy Docker API mentah.
- **DCK-003..006 (P0):** Default-deny pada Compose & container: tolak `privileged`, host PID/network namespace, mount `/var/run/docker.sock`, device passthrough, extra Linux capabilities, dan bind mount di luar direktori tenant.
- **DCK-007 (P0):** Paksa *port binding* kontainer ke `127.0.0.1` atau Docker *internal network* (anti-bypass firewall); ekspos publik dilakukan melalui `proxy-mgr` + SSL otomatis. Terapkan batas CPU/RAM `cgroup v2`.
- **DCK-008..014 (P0/P1):** Lifecycle container & Compose stack dengan job state machine, enkripsi `.env` & private registry credentials, live log streaming (redacted), web terminal `exec` (izin eksplisit + idle timeout + audit), dan App Catalog berversi.
- **CICD-001 (P1):** **Git Webhook Auto-Deploy** untuk GitHub/GitLab/Gitea ke situs statis, PHP/Node, maupun Docker Compose stack dengan verifikasi wajib **HMAC signature**.
- **CICD-002 (P0):** Operasi `git pull` / build hook dijalankan dengan **privilege drop ke UID/GID tenant** dan timeout ketat.
- **CICD-003 (P1):** **Scoped Personal Access Token (PAT)** untuk Public API `/api/v1` guna integrasi sistem billing eksternal dan pipeline CI/CD.

## 4.8 Backup, Restore & Alerting (`BKP`, `ALT`)
- **BKP-001..009 (P0/P1):** Backup terjadwal & on-demand (file web, database dump konsisten, konfigurasi, volume Docker, serta **Panel State Backup** untuk database panel) ke lokal & S3-compatible storage; manifest + SHA-256 checksum; status `verified` hanya setelah integritas/restore terverifikasi; konfirmasi berlapis untuk overwrite restore.
- **ALT-001 (P1):** Aturan threshold alerting otomatis (default: Disk > 85%, RAM kritis > 90%, service `systemd` mati, container *crash-loop*, SSL < 14 hari atau gagal renew, backup gagal).
- **ALT-002 (P1):** Kanal notifikasi: **Webhook, Telegram, Discord, Slack, dan SMTP Relay**.
- **ALT-003 (P0):** **Proteksi SSRF** pada outbound HTTP client notifikasi (blokir resolusi DNS/IP ke `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, dan IPv6 link-local/ULA).

## 4.9 Multi-Node & Kubernetes — Pasca-v1.0 (`MN`, `K8S-NET`)
- **Multi-Node (Fase 5):** Enrollment remote agent terverifikasi, gRPC over mTLS dengan rotasi/revokasi sertifikat, PostgreSQL state store, dan isolasi scope per host.
- **Kubernetes/K3s (Fase 6):** Control Plane mengelola desired workload & policy via `kube-rs` dengan RBAC minimum (bukan `cluster-admin`); Agent mengelola bootstrap/join/drain node.
- **K8S-NET-001 (P0 untuk Fase 6):** Resolusi konflik port 80/443 wajib memakai `--disable=traefik` pada node hybrid atau isolasi peran *Dedicated K3s Node*.

---

# 5. Persyaratan Non-Fungsional

## 5.1 Kinerja & Profil Memori
- **NFR-PERF-001 (P1):** Target RAM idle gabungan `panel-api` + `agentd` **< 80 MB RSS** pada profil single-node minimal (tidak termasuk daemon Docker, Nginx, Database, atau K3s).
- **NFR-PERF-002 (P0):** Setiap klaim benchmark wajib menyertakan laporan reproducible (OS, jumlah site/container, interval telemetry, durasi pengukuran).
- **NFR-PERF-003..004 (P1):** Operasi provisioning berjalan asinkron; *API p95 latency* baca < 100 ms; batas concurrency job per host dan per tenant dapat dikonfigurasi.

## 5.2 Reliability, Keamanan & Retensi
- **NFR-REL-001..006 (P0/P1):** Persisted job state machine, pemulihan pasca-restart (`needs_reconciliation`), idempotency key, per-resource lock, graceful shutdown, dan health/readiness endpoints.
- **NFR-SEC-001..010 (P0/P1):** Non-root API, no arbitrary shell, server-side validation, AES-256-GCM secrets, log redaction, UDS peer auth / mTLS, dependency & secret scanning, signed release artifacts, systemd hardening.
- **NFR-OPS-001 (P1):** Retensi otomatis untuk telemetry (default 30 hari), riwayat job (90 hari), dan log terrotasi agar disk tidak penuh.
- **NFR-OPS-002 (P1):** Mekanisme **Self-Update Panel** dengan verifikasi checksum/signature, pre-migration DB backup, dan atomic binary swap.

---

# 6. Job Engine & Reconciliation

- **State Machine:** `queued` → `scheduled` → `running` → (`retry_wait` → `scheduled` | `succeeded` | `failed` | `cancelled` | `needs_reconciliation`).
- **Aturan Eksekusi:** Setiap job memiliki `job_id`, `correlation_id`, `idempotency_key`, `deadline`, `resource_lock`, dan retry dengan *exponential backoff + jitter*.
- **Prinsip Recovery:** Kegagalan operasi OS tidak diasumsikan otomatis ter-rollback; sistem menggunakan *compensating action* dan *reconciliation loop* yang membandingkan `desired_state` vs `actual_state`.

---

# 7. Struktur Monorepo Lean (9 Crate Inti v1.0)

Untuk menghindari *over-engineering* di tahap awal, v1.0 menggunakan struktur Cargo Workspace ramping berikut (dapat dipecah lebih lanjut hanya saat kompleksitas membutuhkannya):

```text
rustpanel/
├── Cargo.toml                 # Workspace root & sentralisasi dependensi
├── Cargo.lock
├── rust-toolchain.toml
├── justfile
├── apps/
│   ├── panel-api/             # Control plane (Axum HTTP/WS + Auth/RBAC + Job Engine + Alerting + UI)
│   ├── agentd/                # Privileged host daemon (Security Gateway + gRPC UDS/mTLS)
│   └── panel-cli/             # Utilitas admin lokal (recovery, firewall reset-safe, reconcile)
├── crates/
│   ├── proto/                 # Definisi gRPC (.proto) & kontrak versioned API-Agent
│   ├── domain/                # Entitas, validasi, RBAC policy, error types (tanpa driver eksternal)
│   ├── db/                    # Repository SQLx, migrasi PostgreSQL, secrets AES-256-GCM
│   ├── sys-os/                # Linux user/UID, cgroup v2, privilege drop, firewall, SSH, cron, sysinfo
│   ├── proxy-mgr/             # Generator Nginx/Caddy, atomic write, ACME HTTP-01 & DNS-01
│   ├── docker-engine/         # Abstraksi bollard, Compose policy validator, loopback bind guard
│   ├── backup-engine/         # Manifest, SHA-256, dump DB, arsip aman, adapter Lokal & S3
│   ├── templates/             # Template MiniJinja deterministik (vhost, PHP-FPM, systemd, compose)
│   └── k8s-engine/            # Integrasi kube-rs (diaktifkan pada Fase 6 / pasca-v1.0)
├── web/                       # Frontend SPA (React + TypeScript + Vite + Tailwind + shadcn/ui)
├── deploy/                    # Installer preflight, unit systemd hardened, profil keamanan
├── tests/                     # Integration, E2E, Security (SEC-T01..T11), Failure, Performance
└── docs/                      # Engineering Documentation Pack (README + 01..10)
```

**Aturan Batas Dependensi Ketat:**
- `apps/panel-api` **DILARANG** mengimpor `sys-os`, `docker-engine`, `proxy-mgr`, atau `backup-engine` secara langsung.
- `apps/agentd` **DILARANG** menyediakan endpoint shell bebas; setiap operasi harus melalui *Policy Gateway* dan `crates/proto`.

---

# 8. Roadmap & Gate Rilis v1.0

| Fase | Fokus Utama | Exit Criteria |
|---|---|---|
| **Phase 0** | Architecture, Security Baseline & CI Skeleton | PRD v2.1, Threat Model, ADR P0 terkunci (`Accepted`), Cargo Workspace 9 crates + CI gates berjalan. |
| **Phase 1** | Core Platform, Auth/RBAC, UDS Agent & Job Engine | Auth + 2FA, tenant isolation query, UDS peer auth, Agent Policy Gateway, persisted job + restart recovery, audit log lulus test. |
| **Phase 2** | Web Hosting, SSL/DNS-01, Database, File/Cron & Firewall/SSH | Site `cgroup v2`, Nginx atomic reload, PHP-FPM pool, ACME HTTP-01 & DNS-01, File Manager privilege drop, Firewall/SSH anti-lockout lulus E2E & `SEC-T04/T11`. |
| **Phase 3** | Docker, Compose Anti-Bypass & Git Webhook Deploy | Docker socket Agent-only, Compose default-deny, loopback/internal bind (`SEC-T09`), logs/terminal audit, Git HMAC deploy lulus test. |
| **Phase 4** | Backup Terverifikasi, Alerting, Self-Update & Hardening (v1.0) | Restore drill lulus, Alerting anti-SSRF (`SEC-T10`), Scoped PAT, Panel State Backup, installer/upgrade, benchmark RAM & runbook selesai. |
| **Phase 5** | Multi-Node & Remote Agent (Pasca-v1.0) | Enrollment, gRPC mTLS, cert rotation/revoke, PostgreSQL multi-node, remote job recovery lulus test. |
| **Phase 6** | Kubernetes / K3s Integration (Pasca-Multi-Node) | K3s bootstrap (`--disable=traefik` / dedicated node), RBAC minimum `kube-rs`, tenant namespace policy, rolling update & Helm lulus test. |

## Gate Rilis v1.0 (Release Blocking)
1. Nol temuan keamanan **P0** terbuka dan seluruh tes `SEC-T01` hingga `SEC-T11` lulus.
2. Bukti pengujian *cross-tenant isolation* (API, file, database, container, backup) lulus 100%.
3. Verifikasi `panel-api` berjalan non-root dan tidak dapat mengakses `/var/run/docker.sock`.
4. *Backup & Restore drill* nyata lulus dengan validasi manifest & SHA-256.
5. Uji *failure recovery* (kill API/Agent saat job berjalan, disk penuh, proxy reload gagal) lulus.
6. Uji upgrade dari versi Release Candidate beserta *Compatibility Matrix* & laporan benchmark RAM terpublikasi.
