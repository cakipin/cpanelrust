# FIX Record: Universal Branded Welcome `index.html` & Zero-502 Nginx Fallback

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-13` |
| **Severity** | `P1` (UX & Provisioning — `Add Site` menampilkan `502 Bad Gateway`) |
| **Rencana Terkait** | `docs/plans/PLAN_20261213_UNIVERSAL_WELCOME_INDEX.md` |
| **Branch** | `main` |
| **Agen Pelaksana** | `@task-planner` → `@expert-developer` |
| **Status** | `VERIFIED & DEPLOYED` |

---

## 1. Gejala & Langkah Reproduksi (Before)

1. User membuka menu **Sites** → **Add Site** di `https://cpanelrust.webmu.dev` dan membuat domain `chat.webmu.dev` dengan runtime **`rust`** (port `8081`).
2. Setelah provisioning selesai (`status = active`, SSL HTTP-01 aktif), saat mengakses `https://chat.webmu.dev/` di browser, Cloudflare/Nginx menampilkan **`502 Bad Gateway`**.
3. Masalah yang sama juga terjadi pada runtime **`proxy`** serta setiap runtime upstream (`nodejs`, `python`, `rust`) saat aplikasi belum dijalankan atau sedang berhenti.

---

## 2. Akar Masalah Pasti (Root Cause)

1. `crates/templates/src/lib.rs#L116-L126`: Template Nginx `VHOST_TPL` untuk runtime `proxy`/`nodejs`/`rust`/`python` langsung melakukan `proxy_pass http://127.0.0.1:{{ proxy_port }}` tanpa `proxy_intercept_errors on` maupun `error_page 502 503 504` fallback ke static `index.html`.
2. `crates/proxy-mgr/src/installer.rs#L541-L597`: Preset `"rust"` tidak menulis `logo.png` dan `index.html` branded, serta preset `"proxy"` belum tersedia.
3. `apps/panel-api/src/site_installer.rs#L83-L88,L265-L267`: Whitelist `run_install` menolak `"proxy"` dan `after_create` melewati runtime `"proxy"`.
4. `apps/agentd/src/service.rs#L187-L268`: `AgentRpcService::provision_site` tidak membuat `logo.png` & branded `index.html` untuk `rust`, `nodejs`, `python`, maupun `proxy` (khususnya saat `auto_install = false`).

---

## 3. Ringkasan Perubahan (Surgical Diff & Callers)

| File | Perubahan (Before → After) | Callers Dicek |
| :--- | :--- | :--- |
| `crates/templates/src/lib.rs` | Tambah `location = /logo.png` → `@cpanelrust_logo` (`try_files /logo.png =404;`) dan `proxy_intercept_errors on; error_page 502 503 504 = @cpanelrust_welcome;` → `try_files /index.html =502;` + unit test `renders_proxy_and_rust_vhost_with_welcome_fallback_and_no_source_leak`. | `crates/proxy-mgr/src/nginx.rs:281` |
| `crates/proxy-mgr/src/installer.rs` | Preset `"rust"` kini menulis `logo.png` + branded `index.html` (dan `src/main.rs` juga melayani `index.html`/`logo.png`/`/healthz`); tambah preset `"proxy"` (`logo.png` + `index.html`); perbarui unit test `installs_nodejs_rust_python_and_respects_overwrite`. | `apps/agentd/src/service.rs:1239` |
| `apps/panel-api/src/site_installer.rs` | Tambah `"proxy"` ke whitelist `run_install` dan hapus skip `if site.runtime_type == "proxy"` di `after_create`. | `apps/panel-api/src/sites.rs:336`, `apps/panel-api/src/main.rs:136` |
| `apps/agentd/src/service.rs` | `provision_site` kini selalu menulis `logo.png` dan branded Welcome `index.html`/`index.php` (hanya jika file belum ada / `!exists()`) untuk seluruh 7 runtime (`wordpress`, `php`, `nodejs`, `rust`, `python`, `static`, `proxy`). | `apps/panel-api/src/sites.rs:304,702` |
| Live VPS `chat.webmu.dev` | Pasang `index.html` + `logo.png` (`0644`, `site_a7ca1b6c:www-data`) di `/var/www/tes/chat.webmu.dev/public/`, perbarui `/var/lib/cpanelrust/agent/nginx/sites-enabled/chat.webmu.dev.conf`, `nginx -t && systemctl reload nginx`. | `nginx` live reload |

---

## 4. Bukti Verifikasi & Keamanan (After)

### Static & Unit Tests (Lokal)
- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (81 passed, 0 failed)**
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd -p panel-api`: **PASS (18.86s)**

### Live End-to-End Verification (Public Cloudflare HTTPS)
- `https://chat.webmu.dev/` → **`HTTP 200 text/html`** (`chat.webmu.dev Siap Digunakan!`)
- `https://chat.webmu.dev/logo.png` → **`HTTP 200 image/png` (`size=610054`)**
- Anti-Source-Leak `https://chat.webmu.dev/Cargo.toml` → **`CARGO_SAFE_NO_LEAK`** (tidak membocorkan `[package]`)
- Anti-Source-Leak `https://chat.webmu.dev/src/main.rs` → **`MAINRS_SAFE_NO_LEAK`** (tidak membocorkan `TcpListener`)
- Dotfile protection `https://chat.webmu.dev/.env` → **`HTTP 403`**
- Neighbor Regression Check:
  - `https://teswp.webmu.dev/` → **`HTTP 200`**
  - `https://tesnode.webmu.dev/` → **`HTTP 200`**
  - `https://cpanelrust.webmu.dev/` → **`HTTP 200`**
- Layanan VPS: `cpanelrust-agentd`, `cpanelrust-api`, `nginx`, `postgresql`, `mariadb` seluruhnya **`active`**.

### Developer Security Self-Check (Guardrail 11)
- **Verdict:** `SAFE (7/7 poin terverifikasi pada git diff)`
  1. **Auth & Tenant Isolation (A01):** Tidak ada perubahan otentikasi/otorisasi; `site_root` dan `load_authorized_site` tetap terisolasi per tenant.
  2. **Input Validation, Injection, XSS & SSRF (A03/A10):** `domain` dan `preset` tetap tervalidasi ketat; fallback Nginx tidak pernah mengekspos file source code (`try_files /index.html =502;` bukan `$uri`).
  3. **Secret & PII Hygiene (A02):** 0 hardcoded secret, 0 log sensitif.
  4. **State Integrity (A04):** `provision_site` hanya menulis file starter jika `!exists()`, sehingga tidak menimpa file custom user saat `update_site` atau SSL renewal.
  5. **Edge, CORS, Headers (A05/A07):** `X-Frame-Options`, `X-Content-Type-Options`, WAF snippet, dan `location ~ /\.(?!well-known) { deny all; }` tetap utuh (`/.env` = `403`).
  6. **Dangerous Sinks & Dependencies (A06):** 0 dependensi baru, 0 perintah shell baru.
  7. **0 MB RAM Overhead:** Fallback static murni ditangani Nginx tanpa proses dummy.

---

## 5. Regression Watchlist
- Pastikan setiap perubahan `VHOST_TPL` di masa depan **tidak pernah** mengganti `try_files /index.html =502;` menjadi `try_files $uri /index.html =502;` di `@cpanelrust_welcome` agar file source code di `public/` tidak pernah terekspos saat upstream offline (dijaga oleh unit test `renders_proxy_and_rust_vhost_with_welcome_fallback_and_no_source_leak`).
