# FIX_20261213_MULTI_TENANT_SECURITY_AND_USER_DELETE

- **Tanggal:** 2026-12-13
- **Severity:** `CRITICAL (P0)` (`CRIT-01`, `CRIT-02`), `HIGH (P1)` (`HIGH-01`, `HIGH-02`, `BUG-USER-DEL`, `BUG-P1`), `MEDIUM (P2)` (`MOD-P2`)
- **Plan / Tiket:** `docs/plans/PLAN_20261213_FULL_SECURITY_AND_USER_DELETE.md` (`WBS-1` s/d `WBS-7`)
- **Agen:** `@task-planner`, `@expert-developer`, `@qa-engineer`, `@security-auditor`, `@infra-engineer`
- **Status:** `VERIFIED & DEPLOYED ON VPS 139.190.105.108`

---

## 1. Gejala & Akar Masalah (*Before*)
1. **`[BUG-USER-DEL]` Gagal Hapus User `demo` di Dasbor (`HTTP 500`):** Log VPS mencatat `violates foreign key constraint "jobs_actor_id_fkey" on table "jobs"` karena `jobs_actor_id_fkey` tidak memiliki `ON DELETE SET NULL` dan `repo::delete_user_by_id` belum me-null-kan `jobs.actor_id`.
2. **`[CRIT-01]` Eksekusi SQL Superuser pada `query_database` & `import_database`:** `dbprov.rs` menjalankan `psql` sebagai `postgres` dan `mariadb` sebagai `root` meski endpoint dapat dipanggil oleh `tenant_admin` / `site_manager`.
3. **`[BUG-P1]` State Desync `change_database_password`:** Mengganti password DB di panel tidak memperbarui `secrets.ciphertext`/`nonce`, menyebabkan `Restore Backup` memulihkan password lama.
4. **`[CRIT-02]` Eskalasi Multi-Tenant pada `sites.rs`:** `get_site_vhost`/`update_site_vhost` dapat diakses non-admin, dan `update_site_settings` hanya mengecek prefix `/var/www/` (bukan `/var/www/{tenant}/{domain}`).
5. **`[HIGH-01]` Brute-Force TOTP 2FA:** `/api/v1/auth/totp/verify` masuk bucket 300 req/menit dan kegagalan OTP tidak menambah counter lockout / mencabut sesi.
6. **`[HIGH-02]` Tar Root Ownership, Backup `0755` & Template Panel Nginx:** `tar -xzf` sebagai root tanpa `--no-same-owner --no-same-permissions`, `/var/backups/cpanelrust` mode `0755`, dan `configure_panel_domain` belum menyertakan snippet WAF & blokir dotfiles.
7. **`[MOD-P2]` Fake-Success Webhook, Cron & Modularitas:** `test_alert_channel` tidak mengirim HTTP POST nyata, `cron.rs` tidak menulis `/etc/cron.d/`, dan `sites.rs` melampaui `1.000` baris (`1.091` baris).

---

## 2. Ringkasan Perubahan (*Surgical Diff Before ➔ After*)

| File | Perubahan | Callers Dicek |
|---|---|---|
| `crates/db/migrations/0014_security_and_fk_hardening.sql` & `crates/db/src/{repo,hosting}.rs` | Ubah `jobs_actor_id_fkey` & `jobs_tenant_id_fkey` ke `ON DELETE SET NULL`; null-out `jobs.actor_id` di `delete_user_by_id`; tambah `is_user_locked`, `get_alert_channel_secret`, `update_database_secret`. | `admin::delete_user`, `auth::totp_verify`, `alerts::test_alert_channel`, `hosting::change_database_password` |
| `crates/proto/proto/agent.proto`, `apps/agentd/src/{dbprov,service}.rs`, `apps/panel-api/src/{agent_client,hosting}.rs` | Jalankan `query_database` & `import_database` menggunakan kredensial `target.db_user` via `PGPASSWORD`/`MYSQL_PWD` + drop UID `65534 (nobody)` di Linux + blokir meta-command `psql` (`\`); sinkronkan ciphertext pada `change_database_password`. | `panel-api::hosting::{import_database, query_database, change_database_password}` |
| `apps/panel-api/src/{sites,site_sec,main}.rs` | Ekstrak `site_sec.rs` (`390` baris; `sites.rs` turun ke `767` baris `< 1.000`); kunci `get/update_site_vhost` ke `require_admin`; kunci `doc_root` ke `/var/www/{tenant}/{domain}`. | `main.rs`, `SiteDetailPage.tsx`, `SiteVhostLogsTab.tsx` |
| `apps/panel-api/src/{ratelimit,auth,alerts}.rs` | Masukkan `/api/v1/auth/totp/{verify,enroll}` ke `LOGIN_LIMIT`, lockout & revoke sesi pada 5x gagal OTP; kirim HTTP POST HTTPS nyata (tanpa `-L`) pada `test_alert_channel`. | `LoginPage.tsx`, `AlertsTokensPage.tsx` |
| `crates/sys-os/src/{files,cron}.rs`, `apps/agentd/src/backup_mgr.rs`, `crates/proxy-mgr/src/nginx.rs`, `deploy/systemd/cpanelrust-agentd.service` | Tambah `--no-same-owner --no-same-permissions` pada `tar -xzf`, mode `0700` pada `/var/backups/cpanelrust`, sinkronisasi `/etc/cron.d/cpanelrust-{tenant}` (`www-data`), dan snippet WAF + dotfile pada `configure_panel_domain`. | `agentd::service`, VPS systemd unit |

---

## 3. Bukti Verifikasi & Audit *(After)*
- **Static & Unit Tests:** `cargo fmt --check` = **PASS**, `cargo clippy --workspace --all-targets -- -D warnings` = **PASS**, `cargo test --workspace` = **80 passed, 0 failed**, `npm run build` = **PASS**, `npm audit` = **0 CVE**.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7 poin terverifikasi pada git diff)`.
- **Live VPS Verification (`139.190.105.108`):** Migrasi `0014` diterapkan (`jobs_actor_id_fkey ON DELETE SET NULL`), non-destructive rollback test `DELETE FROM users WHERE username = 'demo'` = `DELETE 1` (0 FK error), `/var/backups/cpanelrust` = `0700`, semua 9 service `active`, `teswp.webmu.dev` = `200`, `tesnode.webmu.dev` = `200`.

---

## 4. Transparansi Sisa Backlog P2 (Out-of-Scope Patch Ini)
- Dukungan header `Authorization: Bearer cpr_...` (Personal Access Token) di middleware `session.rs` belum diimplementasikan (token saat ini tersimpan aman di DB namun belum diaktifkan sebagai metode auth API).
- Pemecahan modular lanjutan `< 1.000` baris untuk `apps/agentd/src/service.rs` (`1.497` baris) dan `frontend/src/pages/DatabasesPage.tsx` (`1.027` baris) serta penambahan `requirepass` Redis lokal dijadwalkan terpisah agar tidak mengubah area stabil di luar scope keamanan ini.
