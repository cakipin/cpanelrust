# 08 — Deployment, Upgrade & Operations Design

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Operational Design  

---

## 1. Platform Target & Services

- **Target OS:** Ubuntu Server 22.04/24.04 LTS & Debian 12 (`x86_64`, `arm64`).
- **`rustpanel-api.service`:** Berjalan sebagai user non-root `rustpanel`; akses terbatas ke state store, master key (via secret dir `0600`), dan socket Agent. Dilarang masuk grup `docker`.
- **`rustpanel-agentd.service`:** Berjalan sebagai daemon sistem terpisah dengan `systemd` hardening selektif, memiliki akses UDS (`/run/rustpanel/agentd.sock`, `0660`), firewall/SSH, proxy, dan Docker socket.

---

## 2. Instalasi & Self-Update Panel

### Alur Installer
1. Verifikasi checksum/signature binary rilis.
2. Preflight check (OS, arsitektur, disk, port 80/443, dependensi).
3. Tampilkan rencana perubahan dan minta konfirmasi eksplisit.
4. Buat user `rustpanel`, direktori terpisah (binary read-only, config, state DB, socket, logs, tenant root), dan generate *master key* AES-256-GCM (`0600`).
5. Pasang & amankan PostgreSQL lokal (role `rustpanel_app`, `scram-sha-256`, tanpa listen publik), jalankan migrasi SQLx, pasang unit `systemd`, nyalakan layanan, dan verifikasi `/readyz`.

### Alur Self-Update (NFR-OPS-002)
1. Preflight versi & kompatibilitas protokol API-Agent.
2. Jalankan **Panel State Backup** (consistent `pg_dump` + config) secara otomatis.
3. Verifikasi checksum/signature artifact baru, jalankan migrasi, lakukan atomic binary/symlink swap, dan restart service terurut (`agentd` lalu `panel-api`).
4. Jika health check gagal pasca-update, operator mengikuti prosedur rollback binary + restore backup state (rollback schema tidak diasumsikan otomatis).

---

## 3. Monitoring, Default Threshold & Kanal Notifikasi (v2.1)

| Metrik / Event | Default Threshold | Tingkat Peringatan |
|---|---|---|
| Penggunaan Disk Host / Inode | > 85% (Warning), > 92% (Critical) | Warning / Critical |
| Penggunaan RAM Host | > 90% selama 5 menit | Critical |
| Agent Heartbeat Hilang | > 60 detik | Critical |
| Service `systemd` Utama Mati | Segera terdeteksi | Critical |
| Container Crash-Loop | >= 3 restart dalam 5 menit | Warning / Critical |
| Masa Berlaku SSL | < 14 hari atau gagal auto-renewal | Warning / Critical |
| Backup Gagal / Gagal Verifikasi | Segera setelah job gagal | Critical |

- **Kanal Notifikasi Resmi v1.0:** Webhook HTTP(S) (dengan **SSRF Guard**), Telegram Bot API, Discord Webhook, Slack Webhook, dan SMTP Relay.

---

## 4. Panel State Backup & Tenant Backup
- **Panel State Backup:** Mencadangkan database PostgreSQL panel secara konsisten (`pg_dump`) dan konfigurasi non-secret secara terjadwal. *Master key* dicadangkan melalui prosedur *offline break-glass* terpisah agar ciphertext backup tidak berdampingan dengan kuncinya.
- **Tenant Backup:** Manifest + SHA-256, consistent DB dump, arsip file web & volume Docker ke lokal/S3; hanya ditandai `verified` setelah validasi integritas lulus.

---

## 5. Operational Runbooks (`RB-01` – `RB-10`)

- **RB-01 (API Tidak Terjangkau):** Cek `systemctl status rustpanel-api`, `/readyz`, log terstruktur, koneksi DB, dan izin socket Agent.
- **RB-02 (Agent Offline):** Cek `systemctl status rustpanel-agentd`, izin `/run/rustpanel/agentd.sock`, dan jalankan rekonsiliasi setelah Agent aktif kembali.
- **RB-03 (Docker Daemon Gagal):** Periksa service Docker, disk/inode, dan storage driver; jangan melakukan `prune` volume sebagai tindakan awal.
- **RB-04 (Proxy Gagal Reload):** Pastikan config aktif tetap utuh; periksa error validasi sintaks (`nginx -t`) sebelum aktivasi ulang.
- **RB-05 (Disk Penuh):** Identifikasi direktori penuh (log/staging backup/image); jangan menghapus data tenant otomatis; pause job berat lalu bersihkan sesuai policy.
- **RB-06 (Backup Gagal):** Cek disk staging, koneksi S3, dan kredensial; pastikan status tidak menjadi `verified`.
- **RB-07 (Restore Gagal):** Jaga arsip backup tetap read-only, evaluasi status parsial target, dan jalankan pemulihan terkontrol sebelum membuka akses tenant.
- **RB-08 (Admin Kehilangan Akses / 2FA):** Gunakan akses console host lokal + `panel-cli admin recover`, revoke sesi lama, dan aktifkan ulang 2FA (tercatat audit).
- **RB-09 *(Baru v2.1)* — SSH / Firewall Lockout Recovery:**
  1. Masuk melalui console KVM/VNC penyedia VPS.
  2. Jalankan `panel-cli firewall reset-safe` untuk mengembalikan aturan minimum aman (izinkan port SSH aktif dan port panel, tetap blokir port kontainer internal).
  3. Jika `sshd` bermasalah, pulihkan salinan `sshd_config.bak` terakhir, verifikasi `sshd -t`, lalu restart `sshd`.
  4. Audit penyebab lockout melalui `audit_events` sebelum menerapkan aturan baru.
- **RB-10 *(Baru v2.1)* — Konflik Port 80/443 saat Bootstrap K3s (Fase 6):**
  1. Periksa pemegang port dengan `ss -tulpn | grep -E ':80|:443'`.
  2. Pastikan pada node hybrid K3s dijalankan dengan flag `--disable=traefik` sesuai `ADR-018` sehingga `proxy-mgr` tetap memegang port 80/443.
  3. Jika node ditujukan sebagai *Dedicated K3s Node*, nonaktifkan layanan `proxy-mgr` host dan ubah `node_role` pada inventaris host sebelum bootstrap ulang.

---

## 6. Kebijakan Uninstall
Uninstall default hanya menghapus binary dan unit `systemd` RustPanel. Website tenant, database, volume Docker, dan arsip backup **tidak pernah dihapus** kecuali operator memilih opsi penghapusan eksplisit dengan konfirmasi berlapis.
