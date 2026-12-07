# PLAN_20261207_BACKUP_RUNS_PAGINATION_DELETE_RESTORE

- **Tanggal:** 2026-12-07
- **Track:** `FAST TRACK` (tanpa migrasi DB)
- **Agen:** `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

---

## 1. Tujuan
Menambahkan 3 kapabilitas manajemen riwayat backup pada halaman **Backups** (`BackupsPage.tsx`) dan backend `panel-api` + `agentd`:
1. **Pagination Riwayat Eksekusi Backup:** 10 baris per halaman (`Prev / Next`, indikator halaman & total) + pemotongan rapi teks error panjang (`line-clamp-2`).
2. **Delete Riwayat Backup (`DELETE /api/v1/backups/runs/{id}`):** Hapus baris riwayat (khususnya log lama / `failed`) dengan `ConfirmModal` & audit log.
3. **Restore Backup (`POST /api/v1/backups/runs/{id}/restore`):** Unduh arsip `.tar.gz` dari Cloudflare R2 (`rclone copyto`) atau disk lokal, **verifikasi SHA-256** terhadap `sha256_manifest` di DB, lalu restore dump MariaDB, PostgreSQL, dan `/var/www`.

## 2. Scope File (In-Scope)
- `crates/proto/proto/agent.proto` — `RestoreBackupRequest`, `RestoreBackupResponse`, `rpc RestoreBackup`.
- `crates/db/src/repo.rs` — `get_backup_run`, `delete_backup_run`.
- `apps/agentd/src/backup_mgr.rs` + `apps/agentd/src/service.rs` — `restore_backup` + validasi ketat nama arsip & SHA-256.
- `apps/panel-api/src/agent_client.rs`, `apps/panel-api/src/admin.rs`, `apps/panel-api/src/main.rs` — endpoint `DELETE /api/v1/backups/runs/{id}` & `POST /api/v1/backups/runs/{id}/restore`.
- `frontend/src/api.ts`, `frontend/src/pages/BackupsPage.tsx` — client API, pagination, tombol **Hapus** & **Restore** dengan `ConfirmModal`.

## 3. Security Invariants
- Seluruh endpoint wajib `require_host_admin(&s)?`.
- Nama arsip wajib lolos validasi ketat `cpanelrust-backup-<digits>.tar.gz` (bebas `/` dan `..`).
- Restore wajib memverifikasi `sha256_file` == `expected_sha256` sebelum mengekstrak apa pun.
- Kredensial R2 hanya diteruskan via env var proses `rclone` (bukan argumen CLI / file).
- Seluruh aksi delete & restore dicatat di `audit_logs`.
