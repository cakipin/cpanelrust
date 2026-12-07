# Action Plan & Scope: 1-Click App Installer & Runtime Bootstrapper (WordPress Core, Node.js, Rust, Python, PHP, Static)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK` (Proto gRPC + Agent Installer Engine + Panel API Auto-DB & Endpoint + UI 1-Click Installer)
- **Status:** `DONE` *(Seluruh tiket `T-01` s/d `T-05` selesai, 48/48 Rust tests PASS, frontend `tsc + vite build` 0 error, live E2E WordPress Core 4.251 entries + Auto-DB + 8 CSPRNG salts terverifikasi pada `teswp.local`)*
- **Referensi Masalah:** Screenshot `teswp.local` menunjukkan `wordpress` baru membuat 2 file placeholder (`index.php` 147 B, `wp-config.php` 180 B) — belum mengunduh & mengekstrak WordPress Core asli (`wp-admin/`, `wp-content/`, `wp-includes/`, `wp-login.php`, dll.) serta belum ada tombol 1-Click Installer untuk site eksisting maupun bootstrapper penuh untuk Node.js, Rust, Python, PHP, dan Static.

---

## 1. Latar Belakang & Gap Analisis

Saat ini (`PLAN_20261206_MULTI_RUNTIME_AUTO_SCAFFOLD.md`), pembuatan site sudah mendukung 7 tipe runtime (`php`, `wordpress`, `nodejs`, `rust`, `python`, `static`, `proxy`), namun `ensure_runtime_scaffold()` hanya menulis 1–2 file stub minimal tanpa:
1. **WordPress Core Asli:** Belum mengunduh & mengekstrak rilis resmi `https://wordpress.org/latest.tar.gz` ke `site_root`, belum otomatis membuat entri database di `database_resources` dengan password CSPRNG terenkripsi di tabel `secrets`, dan belum mengisi 8 *CSPRNG security salts* (`AUTH_KEY` s/d `NONCE_SALT`) pada `wp-config.php`.
2. **Rich Runtime Starter & Dependency Bootstrap:** `nodejs`, `rust`, `python`, `php`, dan `static` baru berisi 1 file stub; belum menyediakan struktur proyek siap jalan (`/healthz`, `.env.example`, `.gitignore`, `README.md`, `assets/` untuk static) maupun inisialisasi opsional environment (`npm install --no-audit --no-fund` / `python3 -m venv .venv` bila binary tersedia di host).
3. **1-Click Install untuk Site Eksisting (`teswp.local` dkk.):** Belum ada endpoint `POST /api/v1/sites/{id}/install-app` maupun kartu UI **1-Click App Installer** di tab `Settings` halaman `SiteDetailPage`, sehingga site yang sudah terlanjur dibuat belum bisa di-install ulang/upgrade ke WordPress Core atau starter penuh tanpa menghapus site.

---

## 2. Desain Teknis & Keamanan (`SEC-T02`, `SEC-T04`, `SEC-T10`)

### 2.1. WordPress Core Installer (`preset = "wordpress"`)
1. **Sumber Resmi Terkunci (Anti-SSRF `SEC-T10`):** URL terkunci mutlak ke konstanta `https://wordpress.org/latest.tar.gz` (HTTPS-only via `reqwest` + `rustls`, batas ukuran maksimal `50 MiB`, timeout `60s`, tanpa menerima URL arbitrary dari client).
2. **Local Cache di `agentd`:** Arsip disimpan di `<config_base>/cache/wordpress-latest.tar.gz` (unduh 1x, instalasi berikutnya instan dari cache).
3. **Ekstraksi Aman (`SEC-T04` Anti Zip-Slip & Symlink Attack):**
   - Inspeksi daftar isi arsip via `tar -tvzf` dan `tar -tzf`: tolak mutlak jika ada entry mengandung `..`, diawali `/`, atau bertipe symlink (`l`) / hardlink (`h`).
   - Ekstrak ke `site_root` (yang sudah divalidasi `safe_resolve`) menggunakan `tar -xzf <cache> --strip-components=1 -C <site_root>` agar `wp-admin/`, `wp-content/`, `wp-includes/`, `wp-login.php`, `wp-settings.php`, `index.php`, dll. langsung berada di root site.
4. **Auto-Database + `wp-config.php` Produksi:**
   - Di `panel-api`, saat `preset = "wordpress"` dan `auto_create_db = true` (default): cek apakah site sudah punya DB di `database_resources`. Jika belum, otomatis buat entri DB (`wp_<short_slug>`, user `u_<short_slug>`, password CSPRNG 24 karakter terenkripsi AES-256-GCM di tabel `secrets` via `db::repo::create_database`).
   - `agentd` menulis `wp-config.php` (`0640`) berisi `DB_NAME`, `DB_USER`, `DB_PASSWORD`, `DB_HOST` (`127.0.0.1`), `$table_prefix = 'wp_';`, serta **8 kunci salt CSPRNG 64-karakter** (`AUTH_KEY`, `SECURE_AUTH_KEY`, `LOGGED_IN_KEY`, `NONCE_KEY`, `AUTH_SALT`, `SECURE_AUTH_SALT`, `LOGGED_IN_SALT`, `NONCE_SALT`) dan `require_once ABSPATH . 'wp-settings.php';`.
   - Password DB **tidak pernah** dicatat di `audit_logs`, `tracing::info!`, atau dikembalikan plaintext di response kecuali flag `db_created: true` dengan metadata `db_name` & `db_user`.

### 2.2. Multi-Runtime Bootstrapper (`nodejs`, `rust`, `python`, `php`, `static`)
| Preset | File yang Dihasilkan di `site_root` | Langkah Bootstrap Opsional (Non-Fatal jika Offline/Dry-Run) |
| :--- | :--- | :--- |
| `wordpress` | Full WordPress Core (`wp-admin/`, `wp-content/`, `wp-includes/`, `wp-login.php`, `wp-settings.php`, `index.php`, dll.) + `wp-config.php` ber-8 salt | Auto-create DB di `database_resources` + local tarball cache |
| `nodejs` | `package.json`, `server.js` (HTTP server + `/healthz` JSON + `SIGTERM` graceful shutdown), `.env.example`, `.gitignore`, `README.md` | Jika `run_post_install = true` & binary `npm` ada (non dry-run): `npm install --no-audit --no-fund` |
| `rust` | `Cargo.toml`, `src/main.rs` (TCP/HTTP responder `/`, `/healthz`, env `PORT`), `.env.example`, `.gitignore`, `README.md` | Deteksi ketersediaan `cargo` & laporkan instruksi `cargo build --release` |
| `python` | `requirements.txt`, `app.py` (WSGI/stdlib HTTP server `/`, `/healthz`, env `PORT`), `.env.example`, `.gitignore`, `README.md` | Jika `run_post_install = true` & `python3` ada (non dry-run): `python3 -m venv .venv` |
| `php` | `index.php` (status & info runtime aman tanpa `phpinfo()` bocor), `.htaccess`, `.env.example`, `README.md` | — |
| `static` | `index.html`, `assets/style.css`, `assets/app.js`, `robots.txt` | — |

### 2.3. Mode Aman Overwrite
- Parameter `overwrite: bool` (default `false`): tidak menimpa file milik user yang sudah ada (`wp-config.php` / `server.js` / `index.html`) kecuali user mencentang **"Timpa file starter lama (Overwrite)"** — sangat berguna untuk `teswp.local` yang saat ini berisi 2 file stub lama.

---

## 3. Blast-Radius & Caller Impact Matrix

| Komponen / File | Peran & Dampak | Callers yang Harus Diverifikasi |
| :--- | :--- | :--- |
| `crates/proxy-mgr/src/installer.rs` *(baru)* | Engine download/cache WordPress Core (`reqwest`), validasi & ekstraksi aman `tar` (`SEC-T04`), generator 8-salt `wp-config.php`, dan generator preset `nodejs`/`rust`/`python`/`php`/`static` | `apps/agentd/src/service.rs`, unit test `proxy-mgr` |
| `crates/proxy-mgr/src/lib.rs` | Export `pub mod installer;` | `apps/agentd` |
| `crates/proxy-mgr/Cargo.toml` | Tambah `rand = "0.8"` (sudah ada di `Cargo.lock`) untuk CSPRNG 8-salt `wp-config.php` | Workspace build |
| `crates/proto/proto/agent.proto` | Tambah message `InstallSiteAppRequest`, `InstallSiteAppResponse` & `rpc InstallSiteApp` | `apps/agentd/src/service.rs`, `apps/panel-api/src/agent_client.rs` |
| `apps/agentd/src/service.rs` (842 baris ➔ ~895 baris, `< 1000`) | Implementasi `install_site_app` dengan guard `SEC-T02` (`authorize_agent`) + delegasi ke `proxy_mgr::installer` | `apps/panel-api/src/agent_client.rs` |
| `apps/panel-api/src/agent_client.rs` | Tambah wrapper gRPC `install_site_app(...)` | `apps/panel-api/src/site_installer.rs` |
| `apps/panel-api/src/site_installer.rs` *(baru, modular agar `sites.rs` tetap `< 1000` baris!)* | Handler `POST /api/v1/sites/{id}/install-app` + helper auto-create DB untuk WordPress + helper `auto_install_after_create` | `apps/panel-api/src/main.rs`, `apps/panel-api/src/sites.rs` |
| `apps/panel-api/src/sites.rs` (993 baris ➔ ≤ 999 baris) | Tambah field opsional `#[serde(default)] auto_install: bool` pada `CreateSiteBody` & panggil `site_installer::auto_install_after_create` (≤ 6 baris diff) | `frontend/src/pages/SitesPage.tsx`, `POST /api/v1/sites` |
| `apps/panel-api/src/main.rs` | Daftarkan `mod site_installer;` & route `POST /api/v1/sites/{id}/install-app` | Router Axum |
| `frontend/src/api.ts` | Tambah interface `InstallSiteAppPayload`, `InstallSiteAppResult`, fungsi `siteInstallApp`, & field opsional `auto_install` pada `createSite` | `SiteDetailPage.tsx`, `SitesPage.tsx` |
| `frontend/src/pages/SiteDetailPage.tsx` (547 baris ➔ ~640 baris) | Tambah kartu **"1-Click App Installer"** di tab **Settings** (pilih preset, opsi Auto-DB untuk WP, opsi Overwrite, tombol Install + status file terpasang & info DB) | `App.tsx` |
| `frontend/src/pages/SitesPage.tsx` (686 baris ➔ ~715 baris) | Tambah checkbox **"Auto-Install App Core / Starter saat site dibuat"** di Wizard Langkah 2 (default `true` untuk `wordpress`/`nodejs`/`rust`/`python`/`php`/`static`, disembunyikan untuk `proxy`) | `App.tsx` |
| `docs/API_CONTRACT.md` | Dokumentasi kontrak `POST /api/v1/sites/{id}/install-app` & `rpc InstallSiteApp` | Referensi API |

---

## 4. Scope Lock (In-Scope Whitelist vs Out-of-Scope Frozen)

### ✅ In-Scope Whitelist (13 File)
1. `crates/proxy-mgr/Cargo.toml`
2. `crates/proxy-mgr/src/lib.rs`
3. `crates/proxy-mgr/src/installer.rs` *(baru)*
4. `crates/proto/proto/agent.proto`
5. `apps/agentd/src/service.rs`
6. `apps/panel-api/src/agent_client.rs`
7. `apps/panel-api/src/site_installer.rs` *(baru)*
8. `apps/panel-api/src/sites.rs` *(surgical ≤ 6 baris agar tetap < 1000 baris)*
9. `apps/panel-api/src/main.rs`
10. `frontend/src/api.ts`
11. `frontend/src/pages/SiteDetailPage.tsx`
12. `frontend/src/pages/SitesPage.tsx`
13. `docs/API_CONTRACT.md`

### ⛔ Out-of-Scope (Frozen Boundary — Dilarang Disentuh)
- `migrations/*` & `crates/db/src/*` — Tidak perlu migrasi DB baru; memakai tabel `sites`, `database_resources`, dan `secrets` yang sudah ada.
- `crates/sys-os/src/files.rs` & `frontend/src/components/SiteFileManager.tsx` — File Manager sudah stabil.
- `frontend/src/components/PasswordInput.tsx` & `apps/panel-api/src/auth.rs` — Modul Auth & Password sudah lulus QA & Security.
- `apps/panel-cli/*`, `crates/backup-engine/*`, `crates/docker-engine/*`.

---

## 5. Work Breakdown Structure (WBS)

| Tiket | Agen Spesialis | Deskripsi Pekerjaan | Kriteria Selesai |
| :---: | :--- | :--- | :--- |
| **T-01** | `@expert-developer` | Buat `crates/proxy-mgr/src/installer.rs` (WordPress Core download+cache `https://wordpress.org/latest.tar.gz`, `SEC-T04` tar zip-slip/symlink guard, 8-salt CSPRNG `wp-config.php`, preset `nodejs`/`rust`/`python`/`php`/`static`) + unit tests. | `cargo test -p proxy-mgr` 100% PASS (termasuk test anti zip-slip & 8-salt WP). |
| **T-02** | `@expert-developer` | Tambah `rpc InstallSiteApp` di `agent.proto`, implementasi `install_site_app` (`SEC-T02`) di `apps/agentd/src/service.rs`, dan wrapper di `apps/panel-api/src/agent_client.rs`. | `cargo check --workspace` 0 error, 0 clippy warning. |
| **T-03** | `@expert-developer` | Buat `apps/panel-api/src/site_installer.rs` (`POST /api/v1/sites/{id}/install-app` + auto-create DB untuk WordPress dengan password CSPRNG terenkripsi di `secrets`), daftarkan di `main.rs`, dan kaitkan opsi `auto_install` di `sites.rs` (`< 1000` baris). Update `docs/API_CONTRACT.md`. | `cargo test --workspace` & `cargo clippy --workspace --all-targets` 0 error. |
| **T-04** | `@ui-ux-engineer` | Update `frontend/src/api.ts`, tambah kartu **1-Click App Installer** di `SiteDetailPage.tsx` (tab Settings), dan tambah checkbox **Auto-Install App Core / Starter** di `SitesPage.tsx` Wizard Langkah 2. 100% Semantic CSS Tokens, 0 `window.alert/confirm`, responsive `360x800` & `1440x900`. | `npm run build` & `npx tsc --noEmit` 0 error. |
| **T-05** | `@qa-engineer` + `@security-auditor` | Rebuild & restart `agentd` + `panel-api`, uji live `POST /api/v1/sites/{id}/install-app` pada **`teswp.local`** (verifikasi `wp-admin/`, `wp-content/`, `wp-includes/`, `wp-login.php`, `wp-config.php` ber-8 salt + auto-DB di `database_resources`), uji preset `nodejs`/`rust`/`python`, verifikasi UI di File Manager & tab Settings, serta 7-poin Security Self-Check & `[SECURITY-REPORT]`. | 0 error, file WordPress Core tampil lengkap di File Manager `teswp.local`, 0 secret leak, 0 orphan secrets. |

---

## 6. Neighbor Regression Watchlist
1. **`syiarmu.id` (`php`) & `POST /api/v1/sites` (existing flow):** Pembuatan site tanpa field `auto_install` tetap backward-compatible (`default = false` atau aman saat field tidak dikirim).
2. **Site File Manager (`SiteFileManager.tsx`):** Setelah WordPress Core diekstrak ke `teswp.local`, File Manager harus menampilkan folder `wp-admin`, `wp-content`, `wp-includes` serta file `wp-login.php`, `wp-config.php`, `index.php` tanpa error/overflow.
3. **Tab `Databases` & `Settings` (`SiteDetailPage.tsx`):** Database yang dibuat otomatis oleh WordPress Installer harus tampil di tab `Databases` milik `teswp.local` dan terisolasi pada tenant yang sama.
4. **Zero Orphan Secrets:** Auto-create DB wajib menggunakan transaksi/repo standar `database_resources` + `secrets` sehingga tidak menimbulkan orphan secrets.

---

## 7. `[HANDOFF]`
- **Status Saat Ini:** Menunggu persetujuan eksplisit dari User (**Guardrail 2 — HARD STOP Pra-Eksekusi**).
- **Langkah Berikutnya Setelah Disetujui:** Eksekusi berurutan `T-01` ➔ `T-02` ➔ `T-03` ➔ `T-04` ➔ `T-05` (`@expert-developer` ➔ `@ui-ux-engineer` ➔ `@qa-engineer` ➔ `@security-auditor`).
