# PLAN_20261213_FULL_SECURITY_AND_USER_DELETE

- **Tanggal:** 2026-12-13
- **Jalur:** `FULL TRACK` (`0 → 1 → 2 → 3 → 4 → 5 → 6 → 7`)
- **Confidence Score:** `0.98`
- **Agen Penyusun:** `@task-planner` + `@security-auditor`
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

---

## 1. Root Cause & Lingkup Penutupan Kebocoran
1. **`[BUG-USER-DEL]`:** `jobs_actor_id_fkey` (`FOREIGN KEY (actor_id) REFERENCES users(id)`) tanpa `ON DELETE SET NULL` + `delete_user_by_id` tidak mengosongkan `jobs.actor_id` ➔ gagal menghapus akun `demo` dari Settings ➔ Users & Roles (`HTTP 500`).
2. **`[CRIT-01]`:** `query_database` & `import_database` di `dbprov.rs` berjalan sebagai superuser `postgres`/`root`, bukan `target.db_user` terisolasi.
3. **`[BUG-P1]`:** `change_database_password` tidak memperbarui `password_ciphertext`/`nonce` pada `database_resources -> secrets`.
4. **`[CRIT-02]`:** `get_site_vhost`/`update_site_vhost` terbuka bagi non-admin, dan `update_site_settings` hanya mengecek prefix `/var/www/` (bukan `/var/www/{tenant}/{domain}`).
5. **`[HIGH-01]`:** `/api/v1/auth/totp/verify` tidak masuk bucket `LOGIN_LIMIT` dan gagal OTP tidak memicu lockout/revoke sesi.
6. **`[HIGH-02]`:** `tar -xzf` sebagai `root` di `files.rs` tanpa `--no-same-owner --no-same-permissions`, `/var/backups/cpanelrust` mode `0755`, dan `configure_panel_domain` belum meng-include WAF & dotfile deny.
7. **`[MOD-P2]`:** `sites.rs` (`1.091` baris `> 1.000`), `test_alert_channel` fake-success, dan `cron.rs` belum menyinkronkan `/etc/cron.d/cpanelrust-{tenant}`.

---

## 2. In-Scope Whitelist
1. `crates/db/migrations/0014_security_and_fk_hardening.sql` *(BARU)*
2. `crates/db/src/repo.rs`, `crates/db/src/hosting.rs`
3. `crates/proto/proto/agent.proto`
4. `apps/agentd/src/{dbprov,service,backup_mgr}.rs`
5. `apps/panel-api/src/{agent_client,hosting,sites,site_sec,main,ratelimit,auth,alerts}.rs`
6. `crates/sys-os/src/{files,cron}.rs`, `crates/proxy-mgr/src/nginx.rs`, `deploy/systemd/cpanelrust-agentd.service`
7. `docs/plans/PLAN_20261213_FULL_SECURITY_AND_USER_DELETE.md`, `docs/fixes/FIX_20261213_MULTI_TENANT_SECURITY_AND_USER_DELETE.md`

---

## 3. Matriks WBS

| ID | Spesialis | Deskripsi | Status |
|---|---|---|---|
| **WBS-1** | `@db-architect` | Migrasi `0014` (`ON DELETE SET NULL`), fix `delete_user_by_id`, tambah `is_user_locked`, `get_alert_channel_secret`, `update_database_secret`. | `DONE` |
| **WBS-2** | `@expert-developer` | Least-privilege `query_database` & `import_database` (`db_user` + drop UID `nobody` + tolak `psql` meta-command `\`) + sinkronisasi ciphertext password DB. | `DONE` |
| **WBS-3** | `@expert-developer` | Pecah `site_sec.rs` dari `sites.rs` (`< 1000` baris), kunci raw vhost ke `require_admin`, kunci `doc_root` ke `/var/www/{tenant}/{domain}`. | `DONE` |
| **WBS-4** | `@expert-developer` | Rate-limit & lockout/revoke sesi TOTP, `tar --no-same-owner --no-same-permissions`, backup dir `0700`, dan WAF+dotfile pada `configure_panel_domain`. | `DONE` |
| **WBS-5** | `@expert-developer` | Pengiriman webhook HTTPS nyata (`--proto =https`, no redirect) pada `test_alert_channel` & sinkronisasi `/etc/cron.d/cpanelrust-{tenant}`. | `DONE` |
| **WBS-6** | `@qa-engineer` + `@security-auditor` | Unit tests keamanan, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `npm run build && npm audit`. | `DONE` |
| **WBS-7** | `@infra-engineer` + `@qa-engineer` | Cross-compile `zigbuild`, migrasi `0014` di VPS, deploy `agentd` + `panel-api`, verifikasi live & rollback-probe hapus `demo`, catat `FIX_*.md`, commit & push. | `DONE` |
