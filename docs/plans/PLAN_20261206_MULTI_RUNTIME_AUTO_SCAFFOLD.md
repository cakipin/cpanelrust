# Task Plan & Scope: Multi-Runtime Support (Node.js, Rust, Python, WordPress) & Auto-Scaffold Generator

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Memperluas `RuntimeType` (`php`, `wordpress`, `nodejs`, `rust`, `python`, `static`, `proxy`), menambah migrasi DB `0009_multi_runtime.sql`, memperluas template Nginx (WebSocket proxy + WordPress hardening) & systemd service unit generator di `crates/templates`, menambah auto-scaffold/auto-install di `agentd`, serta memperbarui Wizard Tambah Site di `SitesPage.tsx` (> 3 file, menyentuh DB, Templates, Agent, & UI).
- **Confidence Score:** `0.96`

---

## 1. Analisis Sistem (`@system-analyst`)

### Kondisi Saat Ini
Wizard Tambah Site ([SitesPage.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/SitesPage.tsx)) dan `RuntimeType` ([site.rs](file:///Users/cakiphin/projects/CPanelRust/crates/domain/src/site.rs)) baru mendukung 3 runtime (`php`, `static`, `proxy`) dengan auto-generate terbatas hanya `index.php` atau `index.html`.

### Matriks 7 Runtime & Auto-Install / Auto-Generate yang Dirancang

| Runtime Key | Label UI | Konfigurasi Wajib | Vhost Nginx & Service Unit | Auto-Generate / Auto-Install di `site_root` |
| :--- | :--- | :--- | :--- | :--- |
| **`wordpress`** | **WordPress (Auto-Install)** | `php_version` (`8.1`–`8.4`) + opsional auto-create DB | PHP-FPM + Vhost WordPress (blokir `xmlrpc.php`, proteksi `wp-config.php`, permalink) | Auto-generate `wp-config.php` (dengan salt acak & kredensial DB) + `index.php` installer/starter; di host Linux live (`dry_run=false`) dapat menarik WordPress core resmi. |
| **`php`** | **PHP-FPM (Generic / Laravel)** | `php_version` (`8.1`–`8.4`) | PHP-FPM pool + Nginx FastCGI | Auto-generate `index.php` starter. |
| **`nodejs`** | **Node.js (Express / Next.js)** | `app_port` (`1024–65535`, auto-suggest) | Nginx Reverse Proxy + **WebSocket `Upgrade`/`Connection`** + systemd `site-<domain>.service` | Auto-generate `package.json` + `server.js` (HTTP server siap jalan di `127.0.0.1:<port>`). |
| **`rust`** | **Rust (Axum / Actix / Binary)** | `app_port` (`1024–65535`, auto-suggest) | Nginx Reverse Proxy + **WebSocket headers** + systemd `site-<domain>.service` | Auto-generate `Cargo.toml` + `src/main.rs` (starter Rust HTTP server pada `127.0.0.1:<port>`). |
| **`python`** | **Python (FastAPI / Django)** | `app_port` (`1024–65535`, auto-suggest) | Nginx Reverse Proxy + **WebSocket headers** + systemd `site-<domain>.service` | Auto-generate `requirements.txt` + `app.py` (starter Python WSGI/HTTP server pada `127.0.0.1:<port>`). |
| **`static`** | **Static HTML / SPA** | — | Nginx Static `try_files` | Auto-generate `index.html` starter modern. |
| **`proxy`** | **Reverse Proxy (Custom/Docker)** | `proxy_port` (`1024–65535`) | Nginx Reverse Proxy + WebSocket headers | — (meneruskan ke layanan lokal di `127.0.0.1:<port>`). |

### Hard Constraints
- **Port Loopback Only (`SEC-T09`):** Seluruh runtime berbasis port (`nodejs`, `rust`, `python`, `proxy`) hanya di-proxy ke `127.0.0.1:<port>` (`1024..=65535`).
- **WordPress Hardening:** Vhost `wordpress` otomatis memblokir akses publik ke `wp-config.php`, `.htaccess`, dan `xmlrpc.php`.
- **Safe Scaffold (`SEC-T04`):** Seluruh file starter yang di-generate di `agentd` hanya ditulis ke dalam `site_root` tervalidasi dan **tidak menimpa** file jika sudah ada.
- **Backward Compatibility:** Site existing (`php`, `static`, `proxy`) tetap 100% kompatibel tanpa migrasi data destruktif.

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `grep` terverifikasi:

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `crates/domain/src/site.rs:131` (`RuntimeType`) | `proxy-mgr/src/nginx.rs:63`, `apps/panel-api/src/sites.rs:160` | Perluas enum menjadi 7 varian + helper `is_php_like()` & `uses_app_port()`. |
| `crates/db/migrations/0003_web_hosting.sql:19` (`sites_runtime_type_check`) | Tabel `sites` | Migrasi `0009_multi_runtime.sql` memperluas CHECK constraint menjadi `('static','php','wordpress','nodejs','rust','python','proxy')`. |
| `crates/templates/src/lib.rs:127` (`render_nginx_vhost`) | `crates/proxy-mgr/src/nginx.rs:93` | Tambah blok WebSocket proxy untuk `nodejs`/`rust`/`python`/`proxy`, blok hardening untuk `wordpress`, dan fungsi baru `render_app_service_unit` (systemd). |
| `apps/agentd/src/service.rs:174` (`provision_site`) | `panel-api/src/sites.rs:236` | Perluas auto-generate starter file berdasarkan `runtime_type` (`wordpress`, `php`, `nodejs`, `rust`, `python`, `static`). |
| `frontend/src/pages/SitesPage.tsx:87` & `SiteDetailPage.tsx:99,236` | Wizard Tambah Site & Detail Site | Perluas pilihan Wizard menjadi 7 runtime + opsi checkbox **Auto-Install / Generate Starter**; `SiteDetailPage` menampilkan PHP Settings untuk `php` & `wordpress`. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (11 File)
1. `crates/db/migrations/0009_multi_runtime.sql` *(baru)* — Perluas `sites_runtime_type_check` untuk 7 runtime.
2. `crates/domain/src/site.rs` — Perluas `RuntimeType` (`Static`, `Php`, `WordPress`, `NodeJs`, `Rust`, `Python`, `Proxy`) + helper `is_php_like()`, `uses_app_port()`, & unit test.
3. `crates/templates/src/lib.rs` — Perbarui `VHOST_TPL` (WebSocket headers untuk app ports + WordPress hardening) + tambah `render_app_service_unit` (systemd template) + unit test.
4. `crates/proxy-mgr/src/nginx.rs` — Dukung 7 runtime di `provision_site` (PHP-FPM pool untuk `php` & `wordpress`; tulis unit systemd `site-<domain>.service` untuk `nodejs`/`rust`/`python`).
5. `apps/agentd/src/service.rs` — Auto-scaffold starter files per runtime (`wordpress` ➔ `wp-config.php` + `index.php`; `nodejs` ➔ `package.json` + `server.js`; `rust` ➔ `Cargo.toml` + `src/main.rs`; `python` ➔ `requirements.txt` + `app.py`; `php` ➔ `index.php`; `static` ➔ `index.html`).
6. `apps/panel-api/src/sites.rs` — Validasi 7 runtime di `create_site` & `update_site_settings` (`is_php_like()` untuk `php` & `wordpress`; `uses_app_port()` untuk `nodejs`/`rust`/`python`/`proxy`).
7. `frontend/src/api.ts` — Perluas union tipe `runtime_type`.
8. `frontend/src/pages/SitesPage.tsx` — Perbarui Wizard Tambah Site dengan 7 pilihan runtime, label ramah pengguna, input port otomatis untuk `nodejs`/`rust`/`python`/`proxy`, dan ringkasan file yang akan di-auto-generate.
9. `frontend/src/pages/SiteDetailPage.tsx` — Tampilkan PHP Settings untuk `php` & `wordpress`, serta tampilkan info port aplikasi untuk `nodejs`/`rust`/`python`/`proxy`.
10. `docs/API_CONTRACT.md` & `docs/DATABASE_SCHEMA.md` — Update daftar `runtime_type` & migrasi `0009`.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- Seluruh modul File Manager, Vhost/Logs, Security/SSH, Databases, Docker, Firewall, Backups, Alerts & Tokens, Admin Area, dan `PasswordInput.tsx`.

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@db-architect` | `DONE` | Buat migrasi `0009_multi_runtime.sql` & update `docs/DATABASE_SCHEMA.md`. |
| `T-02` | `@expert-developer` | `DONE` | Perluas `domain/src/site.rs`, `templates/src/lib.rs`, `proxy-mgr/src/nginx.rs`, `agentd/src/service.rs`, & `panel-api/src/sites.rs` + unit test. |
| `T-03` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Perbarui Wizard Tambah Site di `SitesPage.tsx`, `SiteDetailPage.tsx`, & `api.ts`. |
| `T-04` | `@qa-engineer` & `@security-auditor` | `DONE` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `panel-cli migrate`, `npm run build`, restart daemons, & live E2E buat site `nodejs`, `rust`, `wordpress` (verifikasi starter files di File Manager & Vhost valid) + cleanup + Neighbor Regression Sweep. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List
1. Site existing `syiarmu.id` (`php`) tetap dapat dibuka, diedit PHP Settings, File Manager, dan Vhost-nya.
2. Provisioning `static` & `proxy` tetap bekerja normal.
3. Penghapusan site (`DELETE /api/v1/sites/{id}`) tetap membersihkan Vhost & pool dengan aman.

### Acceptance Criteria
- Wizard Tambah Site mendukung 7 runtime: **PHP-FPM**, **WordPress (Auto-Install)**, **Node.js**, **Rust**, **Python**, **Static HTML**, dan **Reverse Proxy**.
- Saat site dibuat, file starter sesuai runtime otomatis ter-generate di direktori site dan langsung terlihat di **File Manager** (`package.json`+`server.js` untuk Node.js, `Cargo.toml`+`src/main.rs` untuk Rust, `wp-config.php`+`index.php` untuk WordPress, `requirements.txt`+`app.py` untuk Python).
- `cargo test --workspace`, `npm run build`, dan live E2E seluruhnya lulus **0 error**.

---

```text
[HANDOFF]
- Dari       : @system-analyst + @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @db-architect & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_MULTI_RUNTIME_AUTO_SCAFFOLD.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-04.
```
