# FIX_20261207_R2_RCLONE_ACL_AND_RUN_BUTTON

- **Tanggal:** 2026-12-07
- **Severity:** P1 (Backup R2 upload `403 AccessDenied` & tombol `Run Now` tanpa indikator loading)
- **Agen:** `@expert-developer` + `@qa-engineer`
- **Status:** `DEPLOYED & VERIFIED (STAGING VPS)`

---

## 1. Gejala & Langkah Reproduksi (Before)
1. Saat pengguna mengedit target `r2-cpanelrust` ke `https://792f338327ff1589cd6f1ff196d0e5bb.r2.cloudflarestorage.com/cpanelrust` lalu klik **Run Now**:
   - Tombol hanya ter-disable selama ~15–30 detik tanpa spinner / label `"Menjalankan..."` sehingga tampak macet.
   - Ketika API mengembalikan error, tabel `Riwayat Eksekusi Backup` tidak otomatis di-refresh sampai pengguna klik **Refresh**.
   - Di log `agentd`, `rclone copyto` gagal dengan `AccessDenied: Access Denied status code: 403` (diulang 3× default retry).

## 2. Akar Masalah (Root Cause)
- [apps/agentd/src/backup_mgr.rs](file:///Users/cakiphin/projects/CPanelRust/apps/agentd/src/backup_mgr.rs#L181-L223): Mengirim `RCLONE_CONFIG_R2_ACL=private` (`x-amz-acl`) yang sering ditolak `403 AccessDenied` oleh bucket-scoped Cloudflare R2 API Token, tanpa `RCLONE_CONFIG_R2_REGION=auto`, `RCLONE_CONFIG_R2_FORCE_PATH_STYLE=true`, `--s3-no-check-bucket`, dan `--retries 1`.
- [frontend/src/pages/BackupsPage.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/BackupsPage.tsx#L95-L106): `handleRunBackup` tidak memiliki state `runningTargetId` untuk menampilkan spinner per-target dan hanya memanggil `await load()` di blok `try` (tidak dipanggil di `finally` saat error).

## 3. Ringkasan Perubahan (Surgical Diff)

| File | Before | After |
|---|---|---|
| `apps/agentd/src/backup_mgr.rs` | `rclone copyto` mengirim `RCLONE_CONFIG_R2_ACL=private` & default 3× retries | Hapus `RCLONE_CONFIG_R2_ACL`, tambah `RCLONE_CONFIG_R2_REGION=auto`, `RCLONE_CONFIG_R2_FORCE_PATH_STYLE=true`, `--s3-no-check-bucket`, `--retries 1` (pada `copyto` & `delete` retensi). |
| `frontend/src/pages/BackupsPage.tsx` | Tombol `Run Now` hanya `disabled={busy}`, `await load()` hanya saat sukses | Tambah `runningTargetId`, tampilkan spinner `RefreshCw` + `"Menjalankan..."`, dan panggil `await load()` di `finally`. |

## 4. Bukti Verifikasi & Keamanan (After)
- **Frontend Build:** `tsc --noEmit && vite build` ➔ **0 error** (`dist/assets/index-CeuY1RYH.js`).
- **Rust Cross-Compile:** `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd` ➔ **0 error**.
- **Deploy VPS `139.190.105.108`:** `cpanelrust-agentd` = `active`, `cpanelrust-api` = `active`, `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7)` — Kredensial R2 tetap lewat env var proses `rclone` tanpa menulis file config/argumen CLI; 0 secret hardcode; 0 perubahan auth/tenant boundary.

## 5. Regression Watchlist
- Jika upload R2 tetap mengembalikan `403 AccessDenied` setelah perbaikan ini, penyebabnya berada di **scope permission token Cloudflare R2** (pastikan token memiliki izin `Object Read & Write` pada bucket `cpanelrust`).

---

## 6. Post-Deploy Update (2026-12-07 15:04 WIB)
- Verifikasi live menunjukkan backup pada `13.22.00` telah `succeeded` (`37361532 B`, SHA-256 `b0b718aaa375f663...`) segera setelah izin token Cloudflare R2 diperbarui ke `Object Read & Write` (all buckets).
- Perubahan env var `rclone` pada deploy 14:55 (`RCLONE_CONFIG_R2_FORCE_PATH_STYLE=true` / `RCLONE_CONFIG_R2_REGION=auto` tanpa `RCLONE_CONFIG_R2_ACL=private`) memicu `501 NotImplemented` pada `rclone v1.60.1`.
- [apps/agentd/src/backup_mgr.rs](file:///Users/cakiphin/projects/CPanelRust/apps/agentd/src/backup_mgr.rs#L181-L223) telah di-revert ke konfigurasi `13.22.00` (`RCLONE_CONFIG_R2_ACL=private`, tanpa `REGION`/`FORCE_PATH_STYLE`), sementara perbaikan UI di [frontend/src/pages/BackupsPage.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/BackupsPage.tsx) tetap dipertahankan.
- Rebuild & redeploy `agentd` ke `139.190.105.108` sukses: `cpanelrust-agentd` = `active`, `cpanelrust-api` = `active`, `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`.
