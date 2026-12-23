# PLAN: Perbaikan Restore PostgreSQL (`Permission denied`) & Scheduler Backup Otomatis (Cron)

- **Tanggal:** 2026-12-23
- **Jalur:** `FULL TRACK` *(memperbaiki eksekusi restore DB di `agentd` + menambah background cron scheduler di `panel-api`)*
- **Confidence Score:** `0.97`
- **Status:** `IN_PROGRESS` *(disetujui User: "susun task plan dengan detail dan kerjakan dengan teliti dan benar")*

---

## 1. Latar Belakang & Akar Masalah (100% Terbukti di VPS Live)

### Bug P0 — Restore PostgreSQL Gagal `Permission denied`
- **Bukti `audit_events` #452 (`2026-12-23 21:26:11 WIB`):**
  ```text
  Restore cpanelrust-backup-1798034991.tar.gz · 1 MariaDB, 0 PostgreSQL, /var/www OK.
  Error: PostgreSQL tesnode: restore gagal: psql: error:
  /var/backups/cpanelrust/restore-tmp-1798035963/dbs/postgres-tesnode.sql: Permission denied
  ```
- **Akar Masalah:** `/var/backups/cpanelrust` bermode **`drwx------ root:root`**. Di `apps/agentd/src/backup_mgr.rs#L771-L785`, `runuser -u postgres -- psql -f <path>` gagal membaca `.sql` karena user `postgres` tidak memiliki izin traverse ke `/var/backups/cpanelrust`.

### Bug P1 — Backup Otomatis (Cron `0 2 * * *`) Belum Pernah Dijadwalkan
- **Bukti:** `apps/panel-api/src/worker.rs` (56 baris) hanya menjalankan `recover_stale_jobs`, `run_autoban_maintenance`, `purge_expired_ssh_keys`, dan `list_expired_ftp_users`. Tidak ada scheduler `backup_targets.schedule_cron` di mana pun.

### Out-of-Scope (Dicatat sebagai Tiket Follow-Up Terpisah)
- **Fase 2 — Full Site Recovery (DB `sites` + Nginx vhost + systemd unit):** Arsip backup saat ini hanya berisi `/var/www` + dump `MariaDB`/`PostgreSQL`. Untuk keamanan & zero regression, penambahan snapshot `sites.json`/vhost/unit dipisahkan ke fase berikutnya agar perbaikan P0 & P1 cepat, bedah-minimal, dan bebas risiko korupsi arsip.

---

## 2. Audit Modularitas & In-Scope Whitelist

| File | Baris Saat Ini | Aksi | Batas |
| :--- | :---: | :--- | :--- |
| `apps/agentd/src/backup_mgr.rs` | `943` | `[MODIFY]` | Stream file `.sql` via `Stdio::from(File::open(path)?)` ke `stdin` `psql` + `runuser` — **tanpa** melonggarkan permission `/var/backups/cpanelrust` (`0700` tetap aman). Tetap `< 1000` baris. |
| `apps/panel-api/src/admin.rs` | `987` | `[MODIFY]` | Hanya tambah `pub(crate)` visibility pada `BackupGuard` & helper `execute_target_backup_internal` (jangan menambah baris berlebihan — tetap `< 1000` baris). |
| `apps/panel-api/src/backup_cron.rs` | `NEW` | `[NEW]` | Evaluator cron 5-field (`min hour dom mon dow`, zona waktu **WIB / UTC+7**), deduplikasi menit terakhir per `target_id`, memanggil `execute_target_backup_internal` dengan `BackupGuard`, plus unit tests lengkap. |
| `apps/panel-api/src/main.rs` | `454` | `[MODIFY]` | Deklarasi `mod backup_cron;`. |
| `apps/panel-api/src/worker.rs` | `56` | `[MODIFY]` | Panggil `backup_cron::tick(&pool, &agent_socket, &key)` setiap 60 detik (tiap 2 tick dari interval 30s) — perlu meneruskan `key: db::crypto::MasterKey` dari `main.rs` (cek caller `spawn_recovery_loop`). |
| `docs/fixes/FIX_20261223_BACKUP_CRON_AND_RESTORE.md` | `NEW` | `[NEW]` | Dokumentasi perbaikan wajib (Guardrail 12). |

---

## 3. Matriks Tiket WBS

| ID | Agen | Deskripsi | Status |
| :--- | :--- | :--- | :--- |
| **WBS-1** | `@system-analyst` | Investigasi log `audit_events`, permission `/var/backups/cpanelrust`, dan `worker.rs`. | `DONE` |
| **WBS-2** | `@expert-developer` | Fix P0 `backup_mgr.rs` — streaming `postgres-*.sql` via `stdin` (keep `0700` root-only!). | `DONE` |
| **WBS-3** | `@expert-developer` | Fix P1 `backup_cron.rs` + wire ke `worker.rs` & `main.rs` (WIB UTC+7, deduplikasi menit, `BackupGuard`, audit log). | `DONE` |
| **WBS-4** | `@qa-engineer` | `cargo test -p agentd -p panel-api`, `cargo clippy -- -D warnings`, cross-compile `x86_64`. | `DONE` |
| **WBS-5** | `@infra-engineer` | Deploy `agentd` + `panel-api` ke VPS (dengan snapshot rollback), uji `stdin` `psql` file `0600`, Neighbor Sweep, & tulis `FIX_*.md`. | `DONE` |

---

## 4. Neighbor Regression Test List
1. `backup_runs` manual trigger (`Run Now`) tetap menggunakan `BackupGuard` single-flight lock.
2. SSH key TTL purge, SFTP TTL revoke, dan auto-ban loop di `worker.rs` tetap berjalan normal.
3. Live sites (`cpanelrust.webmu.dev`, `nodejs-cpanelrust.webmu.dev`, `wp-cpanelrust.webmu.dev`) tetap `HTTP 200`.
4. `drwx------ root:root /var/backups/cpanelrust` **tetap terkunci** `0700` setelah perbaikan.

## 5. Acceptance Criteria
- [ ] `psql` restore membaca SQL via `stdin`, `0` error `Permission denied` pada `postgres-tesnode.sql`.
- [ ] Cron 5-field evaluator lolos unit test (`0 2 * * *`, `*/15 * * * *`, range, list, DOW, WIB UTC+7).
- [ ] `cargo test`, `cargo clippy -- -D warnings`, `cargo zigbuild --release --target x86_64-unknown-linux-gnu` = **0 error / 0 warning**.
- [ ] Semua file kode yang disentuh `< 1000` baris (`sop-scope-enforcer` Gate 2.5).
- [ ] Restore nyata `cpanelrust-backup-1798034991.tar.gz` di VPS **PASS** (1 MariaDB, 1 PostgreSQL `tesnode`, `/var/www OK`).
