# CloudPanel v2 Clean-Room Parity Roadmap — CPanelRust

> **Pendekatan:** 100% *Clean-Room Design* berdasarkan dokumentasi publik resmi CloudPanel v2 (`cloudpanel.io/docs/v2/`) dan arsitektur asli **CPanelRust** (`panel-api` Axum + `agentd` gRPC UDS Sandbox + PostgreSQL + React/TypeScript). Nol kode salinan.

---

## 1. Peta Arsitektur Navigasi CloudPanel v2

```mermaid
flowchart TD
    Top["Topbar: Brand | Dashboard | Sites | Dark/Light | Admin Area | Account"]
    Top --> FE["Frontend Area"]
    Top --> AD["Admin Area"]
    Top --> AC["Account (Profile, TOTP MFA, Timezone)"]

    FE --> D["Dashboard (CPU, RAM, Disk, Load + Info Instance)"]
    FE --> S["Sites List (+ Add Site Wizard)"]
    S --> SD["Site Detail (10 Tab)"]
    SD --> T1["1. Settings (Domain, Root Dir, Site User, PHP/App)"]
    SD --> T2["2. Vhost (Nginx Editor + HTTP/3)"]
    SD --> T3["3. Databases (DB/User + Adminer/phpMyAdmin + Dump)"]
    SD --> T4["4. Varnish Cache (Toggle, TTL, Excludes, Purge)"]
    SD --> T5["5. SSL/TLS (Let's Encrypt & Custom Cert)"]
    SD --> T6["6. Security (Basic Auth, IP/Bot Blocker, Cloudflare)"]
    SD --> T7["7. SSH/FTP (Isolated Site SSH/FTP Users & Keys)"]
    SD --> T8["8. File Manager (Split-Pane Tree + Full Actions)"]
    SD --> T9["9. Cron Jobs (Template Scheduler)"]
    SD --> T10["10. Logs (Nginx Access/Error & PHP-FPM Viewer)"]

    AD --> A1["Users (Admin / Site Manager / User)"]
    AD --> A2["Events (Audit Log)"]
    AD --> A3["Instance (Reboot, Restart Services, Timezone, ProFTPd)"]
    AD --> A4["Backups (Remote S3/SFTP/Rclone + Retention)"]
    AD --> A5["Security (UFW Firewall + Panel Basic Auth)"]
    AD --> A6["Settings (Panel Custom Domain + External DB Servers)"]
```

---

## 2. Struktur Direktori Isolasi per Site

Setiap site diisolasi per OS user (`/home/<siteUser>/`) dengan pembagian direktori standar:
- `/home/<siteUser>/htdocs/<domain>/` — Root kode aplikasi (misal `/public` untuk Laravel/PHP).
- `/home/<siteUser>/logs/` — Log Nginx (`access.log`, `error.log`) dan PHP-FPM (`error.log`).
- `/home/<siteUser>/backups/` — Dump database lokal dan arsip backup site.
- `/home/<siteUser>/tmp/` — Direktori temporary PHP/session terisolasi.
- `/home/<siteUser>/.ssh/` — `authorized_keys` khusus site user (`0700`).
- `/home/<siteUser>/.varnish-cache/` — Konfigurasi/metadata cache per site.

---

## 3. Matriks Gap Parity (Existing CPanelRust vs CloudPanel v2)

| Modul / Fitur | Kondisi Existing CPanelRust | Target CloudPanel v2 | Status |
| :--- | :--- | :--- | :---: |
| **Dashboard Monitoring** | Metrik real-time CPU, RAM, Disk, Load | Grafik time-series (`30m/3h/24h/7d`) + info OS/IP/Hostname | Parsial (70%) |
| **Sites & Wizard** | PHP, Node.js, Static, Reverse Proxy + search/filter | Tambah runtime **Python** & preset template (WordPress/Laravel) | Lengkap (90%) |
| **Site: Settings** | Root Dir, PHP Version, 6 PHP directives + extra | Tambah **Reset Password Site User** langsung di tab Settings | Hampir Lengkap (85%) |
| **Site: Vhost** | Read-only Vhost viewer (`GET /sites/{id}/vhost`) | **Vhost Editor** (edit, validasi `nginx -t`, save, reload, toggle HTTP/3) | Parsial (40%) |
| **Site: Databases** | Create/Delete DB & User | Tambah **Export/Import SQL**, granular permissions, shortcut **Adminer/phpMyAdmin** | Parsial (60%) |
| **Site: Varnish Cache** | Belum ada | Toggle Varnish, TTL, Tag Prefix, Excluded Params/Paths, Purge URL/All | Belum Ada (0%) |
| **Site: SSL/TLS** | Let's Encrypt HTTP-01 & DNS-01 Wildcard | Tambah **Import Custom Certificate** + status/expiry aktif | Parsial (75%) |
| **Site: Security** | Digabung ke Global Firewall & SSH | **Per-Site Basic Auth**, **IP Blocker**, **Bot Blocker**, Cloudflare layer | Parsial (25%) |
| **Site: SSH/FTP** | Global SSH Keys | **Additional SSH/FTP User per site** terisolasi | Parsial (40%) |
| **Site: File Manager** | List, Create File, Mkdir, Edit teks, Upload teks, Delete | **Split-Pane Tree**, `Owner/Permissions/Date`, **Rename, Copy, Move, Download, Chmod, Compress/Extract**, Code Editor | Parsial (35%) |
| **Site: Cron Jobs** | List/Create/Delete cron per site | Tambah **Edit Cron** & **preset template dropdown** | Hampir Lengkap (85%) |
| **Site: Logs** | Belum ada | **Log Viewer** real-time (Nginx Access/Error & PHP-FPM) | Belum Ada (0%) |
| **Admin: Users & Roles** | Multi-tenant di DB/API, UI belum ada | CRUD User + Role (`Admin`, `Site Manager`, `User` per site) | Parsial (30%) |
| **Admin: Events (Audit)** | `AuditPage.tsx` (`/api/v1/audit`) berjalan | Tambah filter by user/action & export | Lengkap (90%) |
| **Admin: Instance** | Belum ada | Status & **Restart Services** (Nginx/PHP-FPM/DB/Redis), **Timezone**, **Reboot** | Belum Ada (0%) |
| **Admin: Security** | Global Firewall Rules + Reset Safe | Tambah **Panel Basic Auth** & IP Whitelist panel | Hampir Lengkap (80%) |
| **Admin: Backups** | Placeholder (`B7`) | Automated Remote Backups (S3/SFTP/Rclone) + retention | Belum Ada (0%) |
| **CLI (`panel-cli`)** | Crate `apps/panel-cli` minimal | Paritas perintah `clpctl` (site, db, ssl, basic-auth) | Parsial (30%) |

### Keunggulan Unik Existing CPanelRust
1. **Docker & Docker Compose Manager** + **Private Container Registry** (`DockerPage.tsx`).
2. **Arsitektur Keamanan Rust:** Pemisahan `panel-api` (unprivileged) dan `agentd` (UDS gRPC + `SecurityGateway` `SEC-T02` + `safe_resolve` `SEC-T04`), serta **TOTP 2FA (MFA)** built-in.
3. **DNS-01 Wildcard SSL Providers** terintegrasi.

---

## 4. Roadmap Implementasi Bertahap (4 Prioritas)

1. **Prioritas 1 (DONE):** **File Manager CloudPanel-Style**
   - Split-Pane UI (Panel Kiri `Add New` + Directory Tree; Panel Kanan Breadcrumb + Tabel 5 kolom `Name, Owner, Permissions, Size, Date`).
   - Fitur lengkap: Create File, Create Folder, Upload (≤ 512 KB), Download, Edit, Rename, Copy, Move, Chmod, Compress (`.tar.gz`/`.tgz`), Extract (anti zip-slip), Delete.
   - Dokumen plan: `docs/plans/PLAN_20261206_CLOUDPANEL_FILE_MANAGER.md`.
2. **Prioritas 2 (DONE):** **Site Logs Viewer & Interactive Vhost Editor**
   - Tab **Logs**: viewer real-time Nginx Access/Error & PHP-FPM logs dengan filter & download.
   - Tab **Vhost**: editor interaktif dengan validasi `nginx -t` + rollback otomatis bila gagal + toggle HTTP/3.
   - Dokumen plan: `docs/plans/PLAN_20261206_LOGS_AND_VHOST_EDITOR.md`.
3. **Prioritas 3 (DONE):** **Per-Site Security, Custom SSL, Database Tools, & SSH/FTP**
   - Tab **Security** per-site (Basic Auth `.htpasswd`, IP Blocker, Bot Blocker).
   - **Import Custom SSL** + indikator expiry di tab **SSL/TLS**.
   - **Database Export/Import SQL** + shortcut **Adminer/phpMyAdmin**.
   - **Site User Password Reset** & **Per-Site SSH/FTP Users**.
4. **Prioritas 4 (DONE):** **Admin Area Lengkap & Ekspansi CLI**
   - **Admin Users & Roles**, **Instance Service Control & Timezone**, **Automated Remote Backups** (Batch 7), **Panel Basic Auth**, dan perluasan perintah `apps/panel-cli`.
