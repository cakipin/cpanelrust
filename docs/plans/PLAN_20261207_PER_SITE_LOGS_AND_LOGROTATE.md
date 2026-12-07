# PLAN: 100% Per-Site Real-Time Logging (Nginx + PHP-FPM) & Logrotate

- **Tanggal:** 2026-12-07
- **Jalur:** `FAST TRACK` *(2 file Rust: `crates/templates/src/lib.rs`, `crates/proxy-mgr/src/nginx.rs` + konfigurasi `logrotate` di VPS)*
- **Status:** `DONE`

---

## 1. Root Cause
- Reader `get_site_logs` membaca dari `/var/lib/cpanelrust/agent/logs/<tenant>/<domain>/{nginx-access,nginx-error,php-fpm-error}.log`, tetapi `apply_site` belum membuat direktori log tersebut, belum menambahkan direktif `access_log`/`error_log` pada vhost Nginx, dan belum mengarahkan `php_admin_value[error_log]` pada dedicated PHP-FPM pool.

## 2. Kontrol Keamanan (`@security-auditor`)
- Isolasi direktori log per-site `0750` (`www-data`), file `0640` (`root:www-data` untuk Nginx, `<site_os_user>:www-data` untuk `php-fpm-error.log`).
- Rotasi otomatis via `/etc/logrotate.d/cpanelrust-sites` (`daily`, `maxsize 50M`, `rotate 7`, `compress`, `copytruncate`) untuk mencegah disk exhaustion.

## 3. In-Scope Whitelist
- `docs/plans/PLAN_20261207_PER_SITE_LOGS_AND_LOGROTATE.md`
- `crates/templates/src/lib.rs`
- `crates/proxy-mgr/src/nginx.rs`

## 4. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **LOG-01** | `@expert-developer` | Tambah `access_log_path` & `error_log_path` pada `VhostSpec` & template Nginx di `crates/templates/src/lib.rs` | `DONE` |
| **LOG-02** | `@expert-developer` | Buat direktori log `0750`, pre-create file log, dan sambungkan Nginx + PHP-FPM `error_log` di `crates/proxy-mgr/src/nginx.rs` | `DONE` |
| **LOG-03** | `@qa-engineer` + `@infra-engineer` | Test, cross-compile `agentd`, deploy + restart `cpanelrust-agentd` & `cpanelrust-api`, pasang `logrotate`, update vhost live, verifikasi log real-time & `/healthz` | `DONE` |
