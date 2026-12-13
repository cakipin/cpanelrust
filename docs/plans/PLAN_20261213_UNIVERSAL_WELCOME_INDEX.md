# Task Plan & Scope: Universal Branded Welcome `index.html` & Zero-502 Fallback

| Field | Nilai |
| :--- | :--- |
| **ID Rencana** | `PLAN_20261213_UNIVERSAL_WELCOME_INDEX` |
| **Tanggal** | `2026-12-13` |
| **Proyek** | CPanelRust (`/Users/cakiphin/projects/CPanelRust`) |
| **Severity** | `P1` (UX & Provisioning Reliability — Add Site menghasilkan `502 Bad Gateway`) |
| **Status** | `APPROVED` (Disetujui User untuk eksekusi langsung) |
| **Specialist Estafet** | `@task-planner` → `@expert-developer` → Self-QA & Security Audit |

---

## 1. Problem Statement & Akar Masalah (Root Cause)

Saat pengguna membuat site baru (`Add Site`) dengan runtime berbasis upstream (`rust` seperti `chat.webmu.dev`, `proxy`, atau saat proses `nodejs`/`python` belum berjalan), browser menampilkan halaman **`502 Bad Gateway`** (Cloudflare/Nginx) alih-alih halaman template Welcome CPanelRust (`HTTP 200`).

Hasil investigasi kode menemukan **4 akar masalah**:
1. **`crates/templates/src/lib.rs#L116-L126` (`VHOST_TPL`)**: Blok `location /` untuk `proxy`, `nodejs`, `rust`, dan `python` langsung menjalankan `proxy_pass http://127.0.0.1:{{ proxy_port }};` tanpa `proxy_intercept_errors on` maupun `error_page 502 503 504` fallback ke static `index.html`.
2. **`crates/proxy-mgr/src/installer.rs#L541-L597` (`install_app`)**: Preset `"rust"` tidak menulis `logo.png` (`write_brand_logo`) dan `index.html` (`render_branded_welcome_html`), sedangkan preset `"proxy"` belum tersedia sama sekali.
3. **`apps/panel-api/src/site_installer.rs#L83-L88,L265-L267`**: Whitelist `run_install` menolak `"proxy"` dan `after_create` melewati `proxy` (`if site.runtime_type == "proxy" { return None; }`).
4. **`apps/agentd/src/service.rs#L187-L268` (`provision_site`)**: Saat `provision_site` berjalan (termasuk ketika `auto_install = false` atau runtime `proxy`), `rust`, `nodejs`, `python`, dan `proxy` tidak dibuatkan `logo.png` + `index.html` branded CPanelRust.

---

## 2. Penguncian Scope File (In-Scope vs Out-of-Scope)

### ✅ In-Scope File Whitelist (Hanya 6 file ini yang boleh disentuh)
1. `docs/plans/PLAN_20261213_UNIVERSAL_WELCOME_INDEX.md` *(NEW)* — Dokumen perencanaan & WBS.
2. `crates/templates/src/lib.rs` *(EDIT)* — Tambah Nginx `@cpanelrust_welcome` & `@cpanelrust_logo` fallback pada `VHOST_TPL` + unit test.
3. `crates/proxy-mgr/src/installer.rs` *(EDIT)* — Tambah `logo.png` + `index.html` pada preset `"rust"`, tambah preset `"proxy"`, dan perbarui unit test.
4. `apps/panel-api/src/site_installer.rs` *(EDIT)* — Izinkan `"proxy"` pada `run_install` dan hapus skip `"proxy"` pada `after_create`.
5. `apps/agentd/src/service.rs` *(EDIT)* — Edit bedah *hanya* di `provision_site` (baris ~187–268) untuk selalu membuat `logo.png` + branded Welcome `index.html`/`index.php` jika belum ada.
6. `docs/fixes/FIX_20261213_UNIVERSAL_WELCOME_INDEX.md` *(NEW)* — Dokumen perbaikan wajib (Guardrail 12).

### 🚫 Out-of-Scope (DILARANG Disentuh)
- Seluruh file `frontend/`, migrasi database (`crates/db/migrations/`), modul Auth/Firewall/Cloudflare/Backup/Docker.
- Site live produksi/tenant lain di VPS: `teswp.webmu.dev`, `tesnode.webmu.dev`, `cpanelrust.webmu.dev`, serta container `cr_tes_tesdocker_app`.
- Refactoring struktural di luar blok kode yang menjadi akar masalah (Guardrail 4).

---

## 3. Blast-Radius & Caller Impact Matrix

| Komponen Diubah | Pemanggil Langsung (Callers) | Dampak & Jaminan Backward-Compatibility |
| :--- | :--- | :--- |
| `templates::render_nginx_vhost` | `crates/proxy-mgr/src/nginx.rs:281` (`NginxManager::provision_site`) | Signature fungsi & `VhostSpec` **tidak berubah**. Semua site PHP/WordPress/Static tidak terdampak. Site `proxy`/`nodejs`/`rust`/`python` tetap 100% meneruskan trafik ke `127.0.0.1:<proxy_port>` saat app aktif, dan hanya jatuh ke `@cpanelrust_welcome` saat upstream mengembalikan `502`/`503`/`504`. |
| `proxy_mgr::install_app` | `apps/agentd/src/service.rs:1239` (`install_site_app`) | Signature tidak berubah. Preset `"rust"` kini ikut menulis `logo.png` + `index.html` (menghormati `overwrite: false`). Preset `"proxy"` ditambahkan secara aditif. |
| `site_installer::run_install` & `after_create` | `apps/panel-api/src/sites.rs:336` (`create_site`), `apps/panel-api/src/main.rs:136` | Signature tidak berubah. Preset `"proxy"` kini valid dan otomatis dibuatkan Welcome page saat `auto_install = true`. |
| `AgentRpcService::provision_site` | `apps/panel-api/src/sites.rs:304,702` (`create_site`, `update_site`) | Hanya menulis `logo.png` & `index.html`/`index.php` jika file **belum ada** (`!exists()`), sehingga **tidak pernah menimpa file milik user** saat `update_site` atau SSL renewal. |

---

## 4. Desain Keamanan (Zero Source Code Leak — Guardrail 11)

- **Anti-Source-Leak:** `location @cpanelrust_welcome` **WAJIB** menggunakan `try_files /index.html =502;` (bukan `try_files $uri /index.html =502;`). Dengan demikian, request ke `/Cargo.toml`, `/src/main.rs`, `/server.js`, `/app.py`, atau `/package.json` saat upstream offline **tidak akan pernah membocorkan isi source code**, melainkan hanya menampilkan `/index.html`.
- **Logo Fallback Terisolasi:** `location = /logo.png` hanya meneruskan ke `@cpanelrust_logo` (`try_files /logo.png =404;`) saat upstream offline; saat aplikasi user aktif, `/logo.png` tetap dilayani aplikasi user.
- **Dotfile Protection Utuh:** `location ~ /\.(?!well-known) { deny all; }` memiliki prioritas regex di atas `location /`, sehingga `/.env`, `/.git/config`, dll. tetap mengembalikan **`HTTP 403 Forbidden`**.
- **0 MB RAM Overhead:** Tidak ada proses dummy yang dijalankan di VPS; seluruh fallback ditangani langsung oleh Nginx.

---

## 5. Work Breakdown Structure (WBS)

- **WBS-1:** Buat dokumen rencana kerja `docs/plans/PLAN_20261213_UNIVERSAL_WELCOME_INDEX.md`.
- **WBS-2:** Perbarui `crates/templates/src/lib.rs` (`VHOST_TPL` + unit test anti-source-leak & fallback).
- **WBS-3:** Perbarui `crates/proxy-mgr/src/installer.rs` (preset `"rust"` + preset `"proxy"` + unit test).
- **WBS-4:** Perbarui `apps/panel-api/src/site_installer.rs` (izinkan `"proxy"` di `run_install` & `after_create`).
- **WBS-5:** Perbarui `apps/agentd/src/service.rs` (`provision_site` selalu siapkan `logo.png` + branded Welcome `index.html`/`index.php` jika belum ada).
- **WBS-6:** Verifikasi lokal (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`), Security Self-Check 7/7, dan cross-compile `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd -p panel-api`.
- **WBS-7:** Deploy ke VPS `139.190.105.108`, perbaiki `chat.webmu.dev` secara retroaktif (`index.html`, `logo.png`, vhost Nginx), verifikasi live end-to-end (`chat.webmu.dev`, `/logo.png`, anti-leak `/Cargo.toml` & `/src/main.rs`, `/.env` 403, neighbor check `teswp.webmu.dev`, `tesnode.webmu.dev`, `cpanelrust.webmu.dev`), tulis `docs/fixes/FIX_20261213_UNIVERSAL_WELCOME_INDEX.md`, commit & push ke `origin/main`.

---

## 6. Rencana Rollback

- Jika `sudo nginx -t` gagal di VPS: kembalikan backup `chat.webmu.dev.conf` sebelum reload (tidak ada downtime).
- Jika binary baru gagal start: kembalikan commit sebelumnya (`05924fd`) dan restart `cpanelrust-agentd` + `cpanelrust-api`.
