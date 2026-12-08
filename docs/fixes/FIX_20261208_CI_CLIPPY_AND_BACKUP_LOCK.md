# FIX_20261208_CI_CLIPPY_AND_BACKUP_LOCK

- **Tanggal:** 2026-12-08
- **Severity:** P1 (CI merah) / P2 (lock backup, restore belum teruji)
- **Plan:** `docs/plans/PLAN_20261208_QA_CLIPPY_BACKUP_LOCK_RESTORE_TEST.md`
- **Agen:** `@expert-developer` + `@qa-engineer`
- **Status:** `DEPLOYED (VPS 139.190.105.108)`, lihat catatan batasan

## 1. CI merah (`clippy -D warnings`, `fmt --check`)
- **Akar masalah:** `too_many_arguments` (`crates/db/src/repo.rs`, `crates/db/src/sites.rs`), borrow ganda (`crates/proxy-mgr/src/installer.rs`, 4 tempat), `if` bersarang (`crates/proxy-mgr/src/nginx.rs`), dan `is_none_or` (Rust 1.82) padahal MSRV di `clippy.toml` 1.75 (`apps/panel-api/src/sites.rs`, `hosting.rs`).
- **Perubahan:** `#[allow(clippy::too_many_arguments)]`, hapus `&` berlebih, gabung kondisi `if` dengan urutan short-circuit yang sama, `is_none_or` diganti `map_or(true, ..)`.
- **Catatan jujur:** `cargo fmt --all` memformat ulang ~20 file lain karena CI juga menjalankan `cargo fmt --check` dan sebelumnya gagal. Ini perubahan format saja, tanpa perubahan logika.

## 2. Lock single-flight backup/restore
- `apps/panel-api/src/error.rs`: varian `Conflict` (HTTP 409).
- `apps/panel-api/src/admin.rs`: `BACKUP_BUSY` (`AtomicBool`) + `BackupGuard` (RAII) pada `trigger_backup_run` dan `restore_backup_run`. Request kedua mendapat `409 backup_or_restore_already_running`.
- Bukti: unit test `single_flight_guard_blocks_second_and_releases_on_drop` lulus.
- **Batasan:** 409 belum diuji lewat HTTP live karena butuh sesi host-admin + 2FA.

## 3. Uji restore di VPS live (aman, hanya DB dummy)
Memanggil fungsi asli `backup_mgr::restore_backup` lewat test `live_restore_probe` (`--ignored`) pada binary yang dikompilasi untuk VPS. Bukan lewat endpoint HTTP.

| Skenario | Hasil |
|---|---|
| Arsip dimodifikasi 1 byte | Ditolak: `SHA-256 mismatch`; marker MariaDB dan PostgreSQL tetap `BEFORE` |
| Arsip valid | `Restored ... · 1 MariaDB, 1 PostgreSQL, /var/www OK`; marker berubah menjadi `AFTER` di keduanya |
| `/var/www` | Tidak berubah (hash daftar file dan mtime identik) |
| File sementara | Tidak tersisa; DB dummy dan folder uji sudah dihapus |

Restore dari Cloudflare R2 belum diuji end-to-end. Yang teruji: jalur `local`, verifikasi SHA-256, dan restore DB.

## 4. Verifikasi akhir
`cargo fmt --check` OK, `cargo clippy --workspace --all-targets -- -D warnings` OK, `cargo test --workspace` semua lulus. VPS: `agentd` dan `api` aktif, `/healthz` ok, `teswp` dan `tesnode` HTTP 200.
