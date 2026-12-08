# PLAN_20261208_QA_CLIPPY_BACKUP_LOCK_RESTORE_TEST

- **Tanggal:** 2026-12-08
- **Agen:** `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DONE (DEPLOYED & VERIFIED)`
- **Sumber:** `[QA-REPORT]` bug hunt 2026-12-08 (temuan #1, #2, #3)

## Scope
| # | Temuan | Perubahan | File |
|---|---|---|---|
| 1 | CI merah (`clippy -D warnings`) | Lint-only, tanpa perubahan perilaku | `crates/db/src/repo.rs`, `crates/db/src/sites.rs`, `crates/proxy-mgr/src/installer.rs`, `crates/proxy-mgr/src/nginx.rs` |
| 3 | Backup bisa berjalan paralel | Lock single-flight (`AtomicBool` + guard RAII), HTTP 409 | `apps/panel-api/src/error.rs`, `apps/panel-api/src/admin.rs` |
| 2 | Restore belum teruji live | Uji aman memakai DB dummy `qa_restore_probe` + arsip tanpa file web | tanpa perubahan kode |

## Out of scope
Temuan #4 (prune lokal lintas target) dan #5 (NOTICE rclone) tidak dikerjakan.

## Protokol uji restore (aman)
1. Hanya DB dummy `qa_restore_probe` (MariaDB + PostgreSQL). Arsip uji hanya berisi `dbs/`, sehingga `/var/www` tidak disentuh.
2. Positif: marker `BEFORE` berubah menjadi `AFTER` di kedua engine.
3. Negatif: arsip yang diubah harus gagal dengan `SHA-256 mismatch` dan data tidak berubah.
4. Bersih-bersih wajib: drop DB dummy, hapus baris target/run sementara, hapus folder uji.
5. Jika uji lewat API butuh auth/2FA yang tidak tersedia, berhenti dan laporkan. Fallback: replikasi manual perintah yang sama, diberi label jelas.

## Hard stop
Maksimal 2 percobaan per langkah gagal. Dilarang menyentuh DB atau `/var/www` milik tenant.
