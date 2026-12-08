# FIX_20261208_FULL_DB_BACKUP_RESTORE_METADATA

- **Tanggal:** 2026-12-08
- **Severity:** P0/P1 (Restore tidak memulihkan user/role DB & registrasi panel `database_resources`, menyebabkan `teswp.webmu.dev` HTTP 500 & menu Databases kosong)
- **Plan:** `docs/plans/PLAN_20261208_FULL_DB_BACKUP_RESTORE_METADATA.md`
- **Agen:** `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DEPLOYED TO VPS 139.190.105.108`

---

## 1. Gejala & Bukti Live (Before)
1. Setelah database dihapus dari panel lalu menjalankan **Restore** dari arsip R2 (`cpanelrust-backup-1796631349.tar.gz`):
   - Tabel fisik MariaDB (`wp_teswp_webmu_dev_371d66` 12 tabel, `wp_teswp_webmu_dev_1446b6` 14 tabel) sebenarnya ter-restore.
   - Namun menu **Databases** tetap kosong dan `https://teswp.webmu.dev/` mengembalikan HTTP 500 **`Error establishing a database connection`**.
2. **Akar Masalah:**
   - `delete_database` menghapus DB fisik, **user/role MariaDB/PG (`mysql.user` `u_%` = 0 baris)**, serta baris `database_resources` + `secrets` yang menautkan DB ke `tenant_id` & `site_id`.
   - `execute_backup` sebelumnya tidak menyimpan metadata `database_resources` + `secrets` ke dalam arsip.
   - `restore_backup` hanya me-restore SQL & `/var/www` tanpa membuat ulang user/password & tanpa mengembalikan registrasi `database_resources` + `secrets`.

## 2. Ringkasan Perubahan (Surgical Diff)
- [crates/proto/proto/agent.proto](file:///Users/cakiphin/projects/CPanelRust/crates/proto/proto/agent.proto): tambah `db_manifest_json` pada `ExecuteBackupRequest`, serta `RestoredDbConfig`, `db_manifest_json`, `restored_mariadb_dbs`, `restored_postgres_dbs`, dan `discovered_configs` pada `RestoreBackupResponse`.
- [crates/db/src/hosting.rs](file:///Users/cakiphin/projects/CPanelRust/crates/db/src/hosting.rs): tambah `DatabaseManifestRow` & `list_database_manifests` (single JOIN `database_resources` + `secrets` + `sites`, anti-N+1).
- [apps/agentd/src/dbprov.rs](file:///Users/cakiphin/projects/CPanelRust/apps/agentd/src/dbprov.rs): tambah `ALTER DATABASE "{db}" OWNER TO "{user}"` pada `Engine::Postgresql` di `provision_sql`.
- [apps/agentd/src/backup_mgr.rs](file:///Users/cakiphin/projects/CPanelRust/apps/agentd/src/backup_mgr.rs) + [apps/agentd/src/service.rs](file:///Users/cakiphin/projects/CPanelRust/apps/agentd/src/service.rs): tulis `dbs/manifest.json` pada backup; saat restore, baca manifest dan pindai `/var/www/*/*` (`wp-config.php` & `.env`) sebagai fallback otomatis bagi arsip R2 lama.
- [apps/panel-api/src/backup_sync.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/backup_sync.rs) + [apps/panel-api/src/main.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/main.rs) + [apps/panel-api/src/admin.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/admin.rs): serialisasi `manifest.json` saat backup, serta rekonsiliasi user/role (`provision_database`) & registrasi ulang `database_resources` + `secrets` secara idempoten saat restore (`admin.rs` tetap < 1000 baris).

## 3. Verifikasi & Keamanan
- `cargo fmt --check`: `FMT_OK`.
- `cargo clippy --workspace --all-targets -- -D warnings`: `CLIPPY_OK` (0 warning, 0 error).
- `cargo test --workspace`: seluruh test unit lulus (`agentd` 11 passed, `panel-api` 6 passed, `db` 7 passed).
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd -p panel-api`: selesai tanpa error (22.09s).
- Deploy VPS `139.190.105.108`: `cpanelrust-agentd` = `active`, `cpanelrust-api` = `active`, `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7)` — nol password plaintext ditulis ke `dbs/manifest.json` (tetap AES-256-GCM `ciphertext` + `nonce`), validasi `safe_db_ident` & `valid_ident` ketat, `require_host_admin` + `BackupGuard` + `audit_events` utuh.
