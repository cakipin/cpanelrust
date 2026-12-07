# 02 — Architecture Design Document (ADD)

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0  

---

## 1. Tujuan & Gaya Arsitektur

Dokumen ini menetapkan rancangan struktur komponen, batas tanggung jawab, topologi jaringan, orkestrasi job, dan desain monorepo RustPanel.

RustPanel mengadopsi pola **Lean Modular Control Plane + Privileged Host Agent + Reconciliation Loop**:
- **Bukan Microservices di v1.0:** Seluruh logika bisnis control plane berada dalam satu binary `panel-api` yang modular agar mudah di-deploy, hemat RAM (< 80 MB target idle), dan rendah latensi.
- **Pemisahan Proses Berdasarkan Privilege:** Operasi sistem operasi, firewall, proxy, dan Docker diisolasi sepenuhnya pada proses `agentd`.

---

## 2. Topologi Sistem Logis

```text
+-------------------------------------------------------------------+
| Klien Eksternal (Browser UI / CLI / CI PAT / Git Webhooks)        |
+---------------------------------+---------------------------------+
                                  | HTTPS (/api/v1, WS/SSE)
                                  v
+-------------------------------------------------------------------+
| Control Plane: rustpanel-api (Non-Root User: rustpanel)           |
|  - Auth/2FA, RBAC & Tenant Ownership Policy                       |
|  - Persisted Job Engine & Reconciliation Scheduler                |
|  - Git HMAC Verifier & Alert Dispatcher (dengan SSRF Guard)       |
|  - Embedded Web UI (rust-embed)                                   |
+----------------+--------------------------------+-----------------+
                 |                                |
     SQLx (PG)   |                                | Typed gRPC (crates/proto)
                 v                                | Lokal: Unix Domain Socket (SO_PEERCRED)
+-----------------------------+                   | Remote (Fase 5): TCP + mTLS
| State Store (PostgreSQL)    |                   v
| + Master Key AES-256-GCM    |   +-------------------------------------------------+
|                             |   | Privileged Host Agent: rustpanel-agentd         |
+-----------------------------+   |  - Agent Security Gateway (Allowlist + Replay)  |
                                  |  - Privilege Drop Worker (UID/GID Tenant)       |
                                  |  - Atomic Config Writer & Validator             |
                                  +--+------------+-------------+----------------+--+
                                     |            |             |                |
                                     v            v             v                v
                              Linux OS/FW/SSH   Proxy/ACME   Docker API      Backup/S3
                             (nftables, cgroup) (Nginx/DNS)  (bollard only)  (SHA-256)
```

---

## 3. Desain Monorepo Lean (9 Crate Inti — ADR-019)

Untuk mencegah *boilerplate* berlebihan dan gesekan *orphan rule* Rust pada fase awal, v1.0 dibatasi pada **3 binary** dan **9 crate inti** (modul internal dipisahkan dengan `mod` di dalam masing-masing crate):

| Komponen | Lokasi | Tanggung Jawab | Batasan Ketat |
|---|---|---|---|
| **Panel API** | `apps/panel-api` | HTTP/WS Axum, Auth/RBAC, Job Engine, Alerting, Git Webhook, Embedded UI. | Non-root. Dilarang impor `sys-os`, `docker-engine`, `proxy-mgr`, `backup-engine`. |
| **Host Agent** | `apps/agentd` | gRPC Server, Security Gateway, eksekutor operasi OS, proxy, Docker, backup. | Tidak terekspos publik di single-node; tanpa shell bebas. |
| **Admin CLI** | `apps/panel-cli` | Recovery admin lokal, `firewall reset-safe`, cek versi/status, manual reconcile. | Hanya untuk operator console host. |
| **Contracts** | `crates/proto` | Definisi `.proto`, versi protokol, tipe envelope request/response. | Shared crate; tanpa logika bisnis. |
| **Domain** | `crates/domain` | Entitas bisnis, aturan validasi, matriks RBAC, state machine job, error types. | Murni Rust/std; tanpa driver DB/HTTP/OS. |
| **Data Layer** | `crates/db` | Repository SQLx (PostgreSQL), migrasi, *envelope encryption* AES-256-GCM. | Semua query tenant wajib menyertakan filter `tenant_id`. |
| **System OS** | `crates/sys-os` | User/UID, `cgroup v2`, privilege drop, `nftables`/`ufw`, SSH (`sshd -t`), cron, `sysinfo`. | Hanya diimpor oleh `agentd` dan `panel-cli`. |
| **Proxy & SSL** | `crates/proxy-mgr` | Render Nginx/Caddy, atomic write, validasi sintaks, ACME HTTP-01 & DNS-01. | Hanya diimpor oleh `agentd`. |
| **Docker** | `crates/docker-engine` | Abstraksi `bollard`, Compose policy validator, loopback/internal bind guard, exec/logs. | Hanya diimpor oleh `agentd`. |
| **Backup** | `crates/backup-engine` | Manifest, SHA-256, consistent DB dump, arsip aman, adapter Lokal & S3. | Hanya diimpor oleh `agentd`. |
| **Templates** | `crates/templates` | Template MiniJinja deterministik untuk vhost, PHP-FPM, systemd slice, compose. | Tanpa side-effect sistem. |
| **Kubernetes** | `crates/k8s-engine` | Client `kube-rs` ber-RBAC terbatas untuk workload K3s (aktif di Fase 6). | Tidak menggunakan `cluster-admin`. |

---

## 4. Desain Komponen Kritis

### 4.1 Agent Security Gateway
Setiap panggilan RPC yang tiba di `agentd` melewati pipeline 5 tahap sebelum dieksekusi:
1. **Transport & Peer Auth:** Verifikasi `SO_PEERCRED` (UID/GID proses `rustpanel`) pada UDS lokal, atau sertifikat klien mTLS pada mode multi-node.
2. **Protocol & Replay Check:** Validasi `protocol_version`, `request_id`, dan `deadline` agar pesan lama tidak dapat diputar ulang.
3. **Allowlist & Schema Validation:** Pastikan operasi terdaftar dalam enum resmi dan parameter memenuhi batas format/ukuran.
4. **Policy Enforcement:** Terapkan kebijakan domain (misal blokir Docker `privileged`, validasi root path tenant, cek anti-lockout firewall).
5. **Scoped Execution & Structured Output:** Jalankan executable dengan path absolut + `argv` terpisah (tanpa `/bin/sh -c`) atau *privilege drop* UID/GID, lalu kembalikan status terstruktur (`SUCCEEDED`, `REJECTED_POLICY`, `NEEDS_RECONCILIATION`, dll.).

### 4.2 Atomic Configuration Activation
Untuk setiap perubahan konfigurasi kritis (Nginx, PHP-FPM, `nftables`, `sshd_config`):
1. Render konten via `crates/templates` (MiniJinja).
2. Tulis ke file sementara pada filesystem yang sama dengan izin POSIX ketat, lalu panggil `fsync`.
3. Simpan salinan cadangan konfigurasi aktif sebelumnya.
4. Jalankan validator resmi (`nginx -t`, `php-fpm -t`, `sshd -t`, `nft -c -f`).
5. Hanya jika validasi lulus (`exit 0`), lakukan atomic `rename()` dan graceful reload layanan.

### 4.3 Job Engine & Reconciliation Loop
- **Persistence:** Semua mutasi infrastruktur disimpan sebagai `Job` dalam transaksi DB singkat *sebelum* panggilan RPC ke Agent dimulai.
- **Concurrency Control:** Setiap resource target menggunakan `lock_key` (misal `site:{id}`, `host:{id}:firewall`) agar dua mutasi paralel tidak saling merusak.
- **Crash Recovery:** Saat `panel-api` restart, job berstatus `running` yang melewati batas *heartbeat/lease* ditandai `needs_reconciliation`. Worker rekonsiliasi memanggil `InspectResource` (read-only) ke Agent untuk menyinkronkan `actual_state` terhadap `desired_state`.

---

## 5. Arsitektur Jaringan & Resolusi Konflik

### 5.1 Pencegahan Docker Bypass Firewall Host (ADR-017)
Secara default, Docker menulis aturan `iptables`/`nftables` di chain `DOCKER-USER`/`PREROUTING` yang memintas aturan `ufw`/`nftables` host saat port dipublikasikan ke `0.0.0.0`.
- **Solusi Arsitektural:** `docker-engine` mewajibkan setiap layanan kontainer yang terekspos HTTP/HTTPS untuk berjalan pada **Docker internal network terisolasi per tenant/proyek** atau terikat secara eksklusif pada **`127.0.0.1:<ephemeral_port>`**.
- Seluruh lalu lintas publik tetap masuk melalui port 80/443 host yang dikelola oleh `proxy-mgr` (dengan TLS & rate-limit), sehingga aturan firewall host tetap menjadi satu-satunya gerbang publik.

### 5.2 Topologi Multi-Node & Resolusi Konflik Port 80/443 K3s (ADR-018)
Pada Fase 5–6, satu `panel-api` mengelola banyak node via gRPC mTLS dengan PostgreSQL sebagai state store:
- **Pemisahan Tanggung Jawab K3s:** `panel-api` (via `k8s-engine`) mengelola *desired workload*, namespace quota, dan policy ke Kubernetes API menggunakan ServiceAccount ber-RBAC terbatas; `agentd` hanya menjalankan *node lifecycle* (install, join, drain, upgrade).
- **Resolusi Bentrok Port 80/443:**
  - **Mode Node Hybrid (Web + Docker + K3s):** `agentd` wajib men-bootstrap K3s dengan flag `--disable=traefik` sehingga `proxy-mgr` host tetap memegang port 80/443 dan meneruskan trafik ke NodePort/Ingress internal K3s.
  - **Mode Dedicated K3s Node (Direkomendasikan untuk Produksi):** Node K3s dipisahkan perannya dari node Web Hosting tradisional sehingga Ingress Controller K3s dapat memegang port 80/443 secara penuh tanpa bentrok.

---

## 6. Observability & Lifecycle Panel

- **Structured Logging:** JSON log (UTC, `component`, `correlation_id`, `job_id`, `tenant_id`) melalui `tracing` dengan lapisan *secret redaction* terpusat.
- **Health Endpoints:** `/healthz` (liveness proses) dan `/readyz` (cek koneksi DB + status heartbeat Agent).
- **Self-Update:** Pembaruan binary terverifikasi checksum/signature dengan *pre-flight migration check*, backup otomatis DB panel, dan atomic symlink/binary swap.
