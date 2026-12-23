# FIX: Restore PostgreSQL (`Permission denied`) & Scheduler Backup Otomatis (Cron WIB)

- **Tanggal:** 2026-12-23
- **Severity:** P0 (Restore PG gagal) & P1 (Backup Cron tidak pernah berjalan)
- **Plan:** `docs/plans/PLAN_20261223_BACKUP_CRON_AND_RESTORE_FIX.md`
- **Agen:** `@system-analyst`, `@expert-developer`, `@qa-engineer`, `@infra-engineer`
- **Status:** `DEPLOYED_AND_VERIFIED_VPS`

---

## 1. Gejala *(Before)*
1. **Restore gagal** pada `cpanelrust-backup-1798034991.tar.gz` (`audit_events` #452):
   ```text
   Error: PostgreSQL tesnode: restore gagal: psql: error:
   /var/backups/cpanelrust/restore-tmp-1798035963/dbs/postgres-tesnode.sql: Permission denied
   ```
2. **Otomatis Backup (cron `0 2 * * *`) tidak pernah jalan** antara `8 Des` dan `23 Des`.
3. **Gap Terpisah (Out-of-Scope Fase 1):** Setelah `site.delete`, Restore mengembalikan `/var/www/tes/nodejs.webmu.dev` tetapi belum me-restore metadata `sites` DB, vhost Nginx, dan unit `site-*.service`.

## 2. Akar Masalah
1. `apps/agentd/src/backup_mgr.rs#L771-L785`: `runuser -u postgres -- psql -f <path>` gagal karena `/var/backups/cpanelrust` bermode `drwx------ root:root`.
2. `apps/panel-api/src/worker.rs`: tidak memiliki scheduler `backup_targets.schedule_cron`.

## 3. Perubahan (Surgical Diff)
| File | Perubahan |
| :--- | :--- |
| `apps/agentd/src/backup_mgr.rs` | Stream file `.sql` via `Stdio::from(fs::File::open(&path)?)` ke `stdin` `psql` (`runuser -u postgres -- psql -v ON_ERROR_STOP=1 -d <db>`). Permission `/var/backups/cpanelrust` tetap `0700 root:root`. |
| `apps/panel-api/src/backup_cron.rs` *(NEW)* | Evaluator cron 5-field (`min hour dom mon dow`, **WIB / UTC+7**), deduplikasi per `(target_id, YYYY-MM-DD HH:MM)`, unit tests. |
| `apps/panel-api/src/admin.rs` | Ekstrak `execute_target_backup_internal` & expose `pub(crate) struct BackupGuard` (shrunk `-60` baris, total `< 930` baris). |
| `apps/panel-api/src/worker.rs` | Panggil `backup_cron::run_scheduled_backups(...)` setiap 60 detik (`tick % 2 == 0`). |
| `apps/panel-api/src/main.rs` | Registrasi `mod backup_cron;` dan panggil `worker::spawn_recovery_loop` setelah `state` siap dengan `state.key.clone()`. |

## 4. Bukti Verifikasi *(After)*
- `cargo test -p agentd -p panel-api` → **`agentd`: 22 passed, 0 failed**; **`panel-api`: 18 passed, 0 failed**.
- `cargo clippy -p agentd -p panel-api --all-targets -- -D warnings` → **0 warning, 0 error**.
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu -p agentd -p panel-api` → **PASS**.
- VPS snapshot rollback: `/usr/local/bin/agentd.bak-pre-backupfix`, `/usr/local/bin/panel-api.bak-pre-backupfix`.
- Permission `/var/backups/cpanelrust`: tetap **`drwx------ 2 root root`**.
- Uji `runuser -u postgres -- psql -v ON_ERROR_STOP=1 -d postgres < /var/backups/cpanelrust/_stdin_qa_test.sql` (file `0600` root-only) → **`PG_STDIN_OK` (1 row)**.
- Semua 7 services VPS `active`, `cpanelrust.webmu.dev` = **`HTTP 200`**, `wp-cpanelrust.webmu.dev` = **`HTTP 200`**.
- **Belum Diverifikasi:** Klik tombol **Restore** ulang pada `cpanelrust-backup-1798034991.tar.gz` melalui sesi UI admin & eksekusi cron aktual pukul `02:00 WIB`.

## 5. Temuan Lanjutan & Patch Kedua (`relation "audit_logs" already exists` + Indikator `%`)
- **Gejala:** Setelah `Permission denied` teratasi, percobaan Restore `cpanelrust-backup-1798034991.tar.gz` (`audit_events` #455) berhenti di:
  `ERROR: relation "audit_logs" already exists` (karena dump lama dibuat tanpa `--clean --if-exists` dan di-restore ke DB `tesnode` yang sudah berisi tabel).
- **Perbaikan:**
  - `apps/agentd/src/backup_mgr.rs`:
    - Tambah flag `--clean --if-exists --no-owner --no-acl` pada `pg_dump` untuk seluruh arsip baru.
    - Saat restore ke DB existing selain `rustpanel`/`postgres`/`template0`/`template1`, jalankan `DROP SCHEMA IF EXISTS public CASCADE; CREATE SCHEMA public;` sebelum streaming SQL dump agar **arsip lama tanpa `--clean`** pun ikut sukses 100%.
  - `frontend/src/pages/BackupsPage.tsx`:
    - Tambah 2 kartu indikator persentase: **Tingkat Sukses Backup (`%` dari `runs` DB)** dan **Tingkat Sukses Restore (`%` sesi + pesan hasil terakhir tanpa terpotong)** memakai Semantic Tokens (`--status-safe`/`--status-warn`/`--status-danger`).
- **Bukti Verifikasi:** `cargo test -p agentd` (`22 passed, 0 failed`), `cargo clippy -p agentd --all-targets -- -D warnings` (`0 warning`), `npm run build` (`0 error`, `index-CediXfXv.js`), `cargo zigbuild` PASS, ter-deploy ke VPS (`agentd.bak-pre-pgclean`), 7 services `active`, `cpanelrust.webmu.dev` & bundle `HTTP 200`.
- **Hasil Restore Nyata User (`audit_events` #456):** `outcome: success` — `Restored cpanelrust-backup-1798034991.tar.gz · 1 MariaDB, 1 PostgreSQL, /var/www OK (MariaDB wp_teswp_webmu_dev_371d66 OK, PostgreSQL tesnode OK)`.

## 6. Fase 2 — Full Site Recovery (`sites` + `tenants` + Nginx Vhost + Systemd)
- **`apps/panel-api/src/backup_sync.rs`:**
  - `build_manifest_json` sekarang membungkus `BackupManifestBundle { databases, tenants, sites }` di dalam field `db_manifest_json` (0 perubahan `agent.proto`, 0 migrasi DB).
  - `parse_manifest_bundle` 100% backward-compatible dengan arsip lama (array JSON `Vec<DbBackupManifestItem>`).
  - Menambahkan `reconcile_restored_sites`: otomatis membuat ulang `tenants` & `sites` yang hilang di PostgreSQL `rustpanel` serta memanggil `agent_client::provision_site` untuk membangun ulang vhost Nginx & systemd unit `site-<domain>.service` (tanpa menimpa file `/var/www` yang sudah di-restore).
- **`apps/panel-api/src/admin.rs`:** Menjalankan `reconcile_restored_sites` sebelum `reconcile_restored_databases` dan mencatat `restored_sites` di pesan hasil + `audit_events`.
- **Verifikasi:** `cargo test -p panel-api` (`18 passed, 0 failed`), `cargo clippy -p panel-api --all-targets -- -D warnings` (`0 warning`), `cargo zigbuild` PASS, deployed (`panel-api.bak-pre-siterecover`), 7 services `active`, `cpanelrust.webmu.dev` & `wp-cpanelrust.webmu.dev` = **`HTTP 200`**.
- **Catatan Penting:** Hanya **arsip backup baru** (yang dibuat mulai sekarang setelah deploy Fase 2) yang memuat daftar `sites` & `tenants` untuk dipulihkan otomatis saat `site.delete`.
