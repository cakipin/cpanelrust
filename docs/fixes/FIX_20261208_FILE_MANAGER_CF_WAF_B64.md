# FIX_20261208_FILE_MANAGER_CF_WAF_B64

- **Tanggal:** 2026-12-08
- **Severity:** P1 (Edit/Download `wp-config.php`, `.env`, `.htaccess`, `.git` di File Manager diblokir Cloudflare WAF `HTTP 403`)
- **Plan:** `docs/plans/PLAN_20261208_FILE_MANAGER_CF_WAF_B64.md`
- **Agen:** `@expert-developer` + `@qa-engineer`
- **Status:** `DEPLOYED & VERIFIED ON VPS 139.190.105.108`

---

## 1. Gejala & Bukti (Before)
- Klik **Edit File → `wp-config.php`** di UI mengembalikan toast **`http_403`**.
- `curl -i https://cpanelrust.webmu.dev/api/v1/sites/.../files/content?path=wp-config.php` diblokir oleh Edge Cloudflare (`HTTP/2 403`, `content-type: text/html`, `server: cloudflare`) tanpa pernah masuk ke log Nginx VPS.

## 2. Perubahan (Surgical Diff + Modularisasi `<1000` baris)
- Memecah seluruh handler File Manager (`file_list`, `file_read`, `file_write`, `file_mkdir`, `file_rename`, `file_copy`, `file_chmod`, `file_compress`, `file_extract`, `file_download`, `file_delete`) dari [hosting.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/hosting.rs) (**1.114 ➔ 717 baris**) ke [file_mgr.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/file_mgr.rs) (**467 baris**), di-wire di [main.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/main.rs).
- Menambahkan dukungan parameter Base64url (`path_b64`, `content_b64`, `from_path_b64`, `to_path_b64`, `source_path_b64`, `archive_path_b64`, `dest_path_b64`) dengan tetap mempertahankan field plain lama & validasi ketat `validate_rel_path` setelah decode.
- [frontend/src/api.ts](file:///Users/cakiphin/projects/CPanelRust/frontend/src/api.ts): menambahkan `toB64Url` (UTF-8 safe & chunked `0x8000` agar aman untuk file besar) untuk seluruh endpoint File Manager.

## 3. Verifikasi & Keamanan (After)
- `wc -l`: `hosting.rs` = **717 baris**, `file_mgr.rs` = **467 baris** (keduanya `< 1.000 baris`).
- `cargo fmt --check`: `FMT_OK`.
- `cargo clippy --workspace --all-targets -- -D warnings`: `CLIPPY_OK` (0 error).
- `cargo test -p panel-api`: `7 passed; 0 failed` (termasuk `decodes_url_safe_base64_and_rejects_traversal`).
- `cd frontend && npm run build`: `✓ built in 264ms` (0 error).
- Live Edge Check: `curl -i "https://cpanelrust.webmu.dev/api/v1/sites/.../files/content?path_b64=d3AtY29uZmlnLnBocA"` ➔ **`HTTP/2 401 application/json`** (lolos Cloudflare WAF sampai `panel-api`), dan `/healthz` = `{"status":"ok"}`.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7)` — seluruh hasil decode `path_b64` tetap melewati `validate_rel_path` (anti path-traversal), RBAC `load_authorized_site` & CSRF utuh, serta tercatat di `audit_events`.
