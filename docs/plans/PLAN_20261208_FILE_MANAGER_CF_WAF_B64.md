# PLAN_20261208_FILE_MANAGER_CF_WAF_B64

- **Tanggal:** 2026-12-08
- **Track:** `FAST TRACK` (Modularisasi `<1000` baris + Base64url anti-WAF)
- **Agen:** `@system-analyst` → `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DONE (DEPLOYED TO VPS 139.190.105.108)`

---

## 1. Gejala & Akar Masalah
1. Klik **Edit File** pada `wp-config.php` memunculkan toast **`http_403`**.
2. Cloudflare Managed WAF memblokir query `?path=wp-config.php` di Edge (`HTTP/2 403`, `content-type: text/html`) sebelum mencapai Nginx/VPS.
3. Selain itu `apps/panel-api/src/hosting.rs` sudah mencapai **1.114 baris** (melanggar batas modularitas `< 1.000 baris/file`).

## 2. Scope File (In-Scope)
- [apps/panel-api/src/file_mgr.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/file_mgr.rs) (**467 baris**): modul baru hasil ekstraksi 11 handler File Manager dari `hosting.rs` + dukungan `path_b64` / `content_b64` (URL-safe Base64) & validasi ketat `validate_rel_path`.
- [apps/panel-api/src/hosting.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/hosting.rs) (**717 baris**): hapus handler File Manager sehingga kembali di bawah batas 1.000 baris.
- [apps/panel-api/src/main.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/main.rs): registrasi `mod file_mgr;` dan arahkan seluruh route `/sites/{id}/files*` ke `file_mgr::*`.
- [frontend/src/api.ts](file:///Users/cakiphin/projects/CPanelRust/frontend/src/api.ts): tambah helper `toB64Url` (UTF-8 chunked via `TextEncoder`) dan kirim `path_b64` / `content_b64` pada seluruh panggilan File Manager.
