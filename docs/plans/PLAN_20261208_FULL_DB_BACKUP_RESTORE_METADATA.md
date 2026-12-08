# PLAN_20261208_FULL_DB_BACKUP_RESTORE_METADATA

- **Tanggal:** 2026-12-08
- **Track:** `FULL BACKUP/RESTORE COHERENCE` (Tanpa migrasi DB)
- **Agen:** `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DONE (DEPLOYED TO VPS 139.190.105.108)`

---

## 1. Masalah & Akar Penyebab
Setelah user menghapus database dari panel (`delete_database`), lalu menekan **Restore** dari Cloudflare R2 (`cpanelrust-backup-1796631349.tar.gz`):
1. Tabel fisik MariaDB/PostgreSQL & file `/var/www` ter-restore, **tetapi menu Databases tetap kosong** dan **`teswp.webmu.dev` error `Error establishing a database connection` (`HTTP 500`)**.
2. **Akar Masalah:**
   - `delete_database` menghapus 3 entitas: database fisik, **user/role DB (`mysql.user` / `pg_roles`)**, dan baris **`database_resources` + `secrets`** (yang menautkan DB ke `tenant_id` & `site_id`).
   - `execute_backup` sebelumnya tidak menyimpan metadata `database_resources` & `secrets` ke dalam arsip.
   - `restore_backup` sebelumnya hanya mengembalikan dump SQL & `/var/www`, **tanpa** membuat ulang user/role + password DB (`GRANT ALL` / `OWNER TO`), dan **tanpa** mendaftarkan ulang baris `database_resources` + `secrets` ke tenant & site induknya.

## 2. Solusi Arsitektur (Backup Baru + Kompatibel Arsip R2 Lama)
1. **Future Backups (`dbs/manifest.json` di dalam `.tar.gz`):**
   - `panel-api` mengambil seluruh baris `database_resources` + `secrets` (`ciphertext` + `nonce`) + `sites.domain`, lalu mengirimnya ke `agentd` untuk ditulis sebagai `dbs/manifest.json` di dalam arsip `.tar.gz` (password tetap terenkripsi AES-256-GCM oleh `MasterKey`, 0 plaintext secret ke R2).
2. **Restore Cerdas (`agentd` + `panel-api`):**
   - `agentd` mengekstrak `dbs/` & `/var/www`, merestore dump SQL MariaDB & PostgreSQL, membaca `dbs/manifest.json` (jika ada), **DAN** memindai `/var/www/*/*/public/wp-config.php` & `.env` (fallback otomatis untuk arsip R2 lama seperti `1796631349` yang belum punya `manifest.json`).
   - `panel-api` (`backup_sync.rs`):
     - Untuk setiap DB hasil restore, mencocokkan `tenant_id`, `site_id`, `db_user`, dan `password` (prioritas: `manifest.json` terdekripsi ➔ `wp-config.php`/`.env` ➔ slug domain vs `sites` + CSPRNG password baru).
     - Memanggil `provision_database` agar user/role + password + `GRANT ALL PRIVILEGES` / `ALTER DATABASE OWNER TO` terbentuk ulang di MariaDB/PostgreSQL.
     - Mendaftarkan ulang ke `database_resources` + `secrets` jika belum terdaftar (idempoten).

## 3. Scope File (In-Scope)
- `crates/proto/proto/agent.proto` — `db_manifest_json` di `ExecuteBackupRequest`; `RestoredDbConfig`, `manifest_json`, `restored_mariadb`, `restored_postgres`, `discovered_configs` di `RestoreBackupResponse`.
- `crates/db/src/hosting.rs` — `DatabaseManifestRow` + `list_database_manifests` (anti-N+1 single JOIN).
- `apps/agentd/src/dbprov.rs` — tambah `ALTER DATABASE "{db}" OWNER TO "{user}"` pada `Engine::Postgresql` di `provision_sql`.
- `apps/agentd/src/backup_mgr.rs` + `apps/agentd/src/service.rs` — tulis `dbs/manifest.json` saat backup, baca manifest + pindai `wp-config.php`/`.env` saat restore, unit test parser.
- `apps/panel-api/src/backup_sync.rs` (modul baru < 300 baris agar `admin.rs` tetap < 1000 baris) + `apps/panel-api/src/main.rs` + `apps/panel-api/src/admin.rs`.

## 4. Security Self-Check Target
- Nol password plaintext ditulis ke `dbs/manifest.json` (tetap AES-256-GCM `ciphertext` + `nonce`).
- Parser `wp-config.php`/`.env` & nama DB tetap divalidasi ketat lewat `safe_db_ident` / `valid_ident` / `valid_password`.
- Seluruh endpoint tetap dilindungi `require_host_admin` + `BackupGuard` single-flight + audit log.
