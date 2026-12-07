# 01 — Proses Bisnis & User Journey (ProBis)

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0  

---

## 1. Tujuan

Dokumen ini mendefinisikan aktor, batasan hak akses operasional, serta 10 alur proses bisnis utama (**BP-01** hingga **BP-10**) beserta kondisi gagal dan langkah pemulihannya agar perilaku sistem selaras dengan kebutuhan nyata pengelolaan hosting dan infrastruktur.

---

## 2. Aktor & Matriks Tanggung Jawab

| Aktor | Ruang Lingkup Akses | Tanggung Jawab Operasional |
|---|---|---|
| **System Admin** | Global (Host + Semua Tenant) | Instalasi panel, manajemen firewall/SSH, kuota reseller/tenant, pembaruan panel, backup state, dan investigasi insiden. |
| **Reseller** | Multi-Tenant (Milik Sendiri) | Membuat akun tenant di bawah kuotanya, mengalokasikan batas site/DB/container, dan memantau penggunaan resource klien. |
| **Tenant Admin** | Single Tenant | Mengelola situs, domain, SSL/DNS-01, database, file manager, cron, Docker Compose, Git Webhook, dan backup tenantnya. |
| **Tenant Member** | Scoped Resource dalam Tenant | Operasi harian terbatas sesuai izin granular (misal baca log, deploy project tertentu) tanpa mengubah peran/keamanan. |
| **Automation / CI Client** | Scoped PAT / Git Webhook | Memicu provisioning via Public API atau auto-deploy via HMAC webhook tanpa sesi browser. |

---

## 3. Alur Proses Bisnis Inti

### BP-01 — Onboarding Host & Inisialisasi Admin
1. Operator menjalankan installer preflight (cek OS, arsitektur, disk, port 80/443).
2. Installer membuat user `rustpanel` (non-root), mengatur socket UDS Agent, membuat *master key* AES-256-GCM (`0600`), dan menyiapkan database PostgreSQL lokal (role `rustpanel_app` hak minimum, `scram-sha-256`) dan menjalankan migrasi SQLx.
3. Layanan `rustpanel-agentd` dan `rustpanel-api` dinyalakan dan diverifikasi kesehatannya.
4. Admin melakukan setup akun awal dan **wajib mengaktifkan 2FA (TOTP)** sebelum membuka fitur manajemen host.
- **Kondisi Gagal:** Jika port bentrok atau preflight gagal, installer berhenti tanpa memodifikasi layanan eksisting.

### BP-02 — Onboarding Tenant & Isolasi Akun
1. System Admin atau Reseller membuat Tenant baru beserta profil kuota (disk, CPU, RAM, jumlah site/DB/container).
2. `panel-api` membuat entitas `Tenant` dan mengirim job `ProvisionTenant` ke `agentd`.
3. `agentd` mengalokasikan UID/GID Linux khusus, direktori root terisolasi, dan `systemd` slice `cgroup v2`.
4. Status tenant berubah `active` dan tercatat pada `audit_events`.
- **Kondisi Gagal:** Jika pembuatan user OS gagal, job masuk status `failed` atau `needs_reconciliation`; tenant tidak dapat membuat resource sampai rekonsiliasi selesai.

### BP-03 — Provisioning Website Tradisional (Web, PHP-FPM, File, Cron)
1. Tenant Admin mengajukan pembuatan site (domain, versi PHP-FPM atau reverse proxy port).
2. `panel-api` memvalidasi kepemilikan tenant, kuota, dan format domain, lalu membuat Job (`idempotency_key`) dan mengembalikan `202 Accepted`.
3. `agentd` membuat direktori document root (UID/GID tenant), membuat pool PHP-FPM terisolasi, merender konfigurasi Nginx via MiniJinja, menulis secara *atomic*, menjalankan `nginx -t`, lalu melakukan graceful reload.
4. Tenant mengelola file melalui File Manager atau menjadwalkan Cron (semua operasi filesystem di Agent menjalankan *privilege drop* ke UID/GID tenant).
- **Kondisi Gagal:** Jika `nginx -t` gagal, konfigurasi sementara dibuang, konfigurasi aktif tetap utuh, dan job ditandai `failed` dengan kode error aman.

### BP-04 — Penerbitan SSL (ACME HTTP-01 & DNS-01 Wildcard)
1. Tenant Admin mengaktifkan SSL standar (HTTP-01) atau Wildcard SSL (`*.domain.com`) dengan memilih `DnsProvider` (misal Cloudflare) yang tokennya tersimpan terenkripsi.
2. `agentd` menjalankan challenge ACME (menaruh token webroot atau memanggil API DNS provider untuk record `_acme-challenge`).
3. Sertifikat diterbitkan, private key disimpan dengan izin `0600`, konfigurasi HTTPS Nginx divalidasi ulang dan di-reload.
4. Scheduler memantau masa berlaku dan memicu auto-renewal 30 hari sebelum kedaluwarsa.
- **Kondisi Gagal:** Jika propagasi DNS atau challenge gagal, sertifikat lama tetap aktif; jika sisa masa berlaku < 14 hari, sistem memicu Alert (**BP-10**).

### BP-05 — Manajemen Database Tenant
1. Tenant Admin membuat database baru (MariaDB/MySQL atau PostgreSQL).
2. `panel-api` menggenerasi kredensial acak kuat, menyimpannya terenkripsi di `secrets`, dan mengirim job `CreateDatabase` ke `agentd`.
3. `agentd` membuat database dan user dengan hak akses minimum (hanya pada database terkait).
4. Password ditampilkan satu kali di UI; akses selanjutnya menggunakan mekanisme reset/rotasi yang diaudit.

### BP-06 — Deployment Aplikasi Docker & Compose Stack
1. Tenant Admin mengirim spesifikasi Docker Compose dan variabel `.env`.
2. `panel-api` mengenkripsi secret `.env`, mengecek kuota tenant, dan membuat Job deploy.
3. `agentd` mengevaluasi **Docker Security Policy**: menolak `privileged`, host namespace, mount `/var/run/docker.sock`, dan bind mount di luar direktori tenant.
4. `agentd` memaksa port kontainer terikat ke `127.0.0.1` atau Docker *internal network* (anti-bypass firewall), men-deploy via `bollard` dengan batas `cgroup v2`, lalu menghubungkan domain via `proxy-mgr`.
5. Tenant memantau log real-time atau membuka Web Terminal (khusus role berizin, dengan idle timeout dan audit penuh).
- **Kondisi Gagal:** Pelanggaran policy ditolak instan (`REJECTED_POLICY`) sebelum menyentuh Docker daemon.

### BP-07 — Backup Terjadwal, Verifikasi & Restore Drill
1. Scheduler atau Tenant Admin memicu backup (file situs, consistent DB dump, volume Docker, atau Panel State Backup).
2. `agentd` membuat arsip, menyusun manifest + SHA-256 checksum, dan mengunggah ke penyimpanan lokal atau S3-compatible.
3. Sistem menjalankan verifikasi checksum dan metadata; status backup hanya menjadi `verified` setelah validasi lulus.
4. Saat Restore diminta, sistem menampilkan pratinjau target, mewajibkan konfirmasi berlapis untuk overwrite, memverifikasi integritas arsip, dan mengeksekusi pemulihan terisolasi sebelum aktivasi.
- **Kondisi Gagal:** Upload parsial atau mismatch checksum menggagalkan status `verified` dan memicu Alert.

### BP-08 — Manajemen Firewall Host & Akses SSH (Anti-Lockout)
1. System Admin menambahkan/mengubah aturan firewall (`nftables`/`ufw`) atau konfigurasi SSH (tambah/hapus SSH key, ubah port, nonaktifkan password login).
2. `panel-api` membuat job konfigurasi dengan audit log wajib.
3. `agentd` menjalankan **Anti-Lockout Safeguard**: memastikan port SSH aktif dan port akses panel tetap terbuka; untuk perubahan `sshd_config`, wajib lolos `sshd -t` sebelum reload.
- **Kondisi Gagal:** Aturan yang berpotensi mengunci admin ditolak (`REJECTED_POLICY`). Jika terjadi insiden eksternal, operator menggunakan `panel-cli firewall reset-safe` dari console host (`RB-09`).

### BP-09 — Git Webhook Auto-Deploy & Integrasi Public API (PAT)
1. Tenant Admin menghubungkan repositori Git (GitHub/GitLab/Gitea), menghasilkan *webhook secret* terenkripsi, dan menentukan branch target.
2. Saat `git push` terjadi, `panel-api` menerima POST `/api/v1/webhooks/git/{trigger_id}` dan memverifikasi **HMAC signature**.
3. Jika valid, job `RunGitDeploy` dibuat dengan `idempotency_key` berbasis commit SHA.
4. `agentd` melakukan *privilege drop* ke UID/GID tenant untuk `git pull` dan build/redeploy Compose atau reload runtime.
5. Untuk integrasi billing/otomasi eksternal, klien memakai Scoped PAT (`/api/v1`) dengan batas izin RBAC ketat.
- **Kondisi Gagal:** Signature invalid ditolak (`401`) dan dicatat sebagai event keamanan; kegagalan build mempertahankan rilis aktif sebelumnya.

### BP-10 — Deteksi Insiden, Alerting & Notifikasi
1. Collector memantau threshold host & layanan secara berkala (Disk > 85%, RAM > 90%, service mati, container *crash-loop*, SSL < 14 hari, backup gagal).
2. Saat ambang batas terlampaui, `panel-api` mengevaluasi aturan deduplikasi (*cooldown*) dan mengirim notifikasi ke kanal terdaftar (Webhook, Telegram, Discord, Slack, SMTP).
3. Sebelum mengirim HTTP webhook keluar, **SSRF Guard** memvalidasi IP tujuan bukan alamat privat/loopback/metadata cloud.
- **Kondisi Gagal:** Kegagalan pengiriman notifikasi di-retry dengan backoff dan dicatat pada log sistem tanpa mengganggu layanan hosting.
