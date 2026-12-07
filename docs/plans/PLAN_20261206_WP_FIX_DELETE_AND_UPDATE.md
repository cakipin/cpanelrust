# Action Plan & Scope: Fix WordPress Installer, Clean Site Delete, 1-Click WP Update & 2-Step Delete Verification

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` *(Opsi C `flate2`+`tar` murni Rust terpasang di staging; `WP_INSTALL` 4.250 entries + `WP_UPDATE` v7.1.5 keduanya `200 OK`; `https://teswp.webmu.dev` live merender `WordPress › Installation` dengan 0 error)*
- **Referensi Masalah:** Screenshot `teswp.webmu.dev` menampilkan `Error establishing a database connection` setelah site dihapus & dibuat ulang; file situs tidak terhapus saat domain dihapus; belum ada fitur update WordPress Core dari panel; hapus site masih 1 langkah konfirmasi.

---

## 1. Akar Masalah (`@system-analyst`)

1. **Sisa File & `wp-config.php` Lama Saat Hapus Site (`crates/proxy-mgr/src/nginx.rs#L317-L332`):**
   - `delete_site` hanya menghapus file vhost dan PHP pool — **tidak menghapus direktori `/var/www/<tenant>/<domain>`**, tidak menghapus sertifikat di `cpanelrust/ssl/<domain>`, dan tidak me-reload Nginx. Akibatnya saat domain dibuat ulang, `wp-config.php` lama (dengan kredensial DB lama) masih tertinggal di disk.
2. **Blocking `tar` di Async Handler & Izin `www-data` (`crates/proxy-mgr/src/installer.rs` & `nginx.rs`):**
   - `std::process::Command::new("tar")` berjalan sinkron di dalam Tokio async handler sehingga pada VPS 1 vCPU dapat memblokir worker thread dan memicu `h2 protocol error` sebelum `wp-config.php` baru ditulis.
   - `wp-config.php` & `wp-content/` belum otomatis di-`chgrp www-data` agar PHP-FPM (`www-data`) dapat membaca/menulis tanpa error.
   - `nginx.rs` masih mengarahkan `fastcgi_pass` ke `/run/php/php{ver}-{domain}.sock` alih-alih `/run/php/php{ver}-fpm.sock`.
3. **Belum Ada Update WordPress Core Aman:**
   - Belum ada aksi **Update WordPress Core** yang menyegarkan tarball `latest.tar.gz` dan hanya memperbarui `wp-admin/`, `wp-includes/`, serta file root `wp-*.php` tanpa menyentuh `wp-content/` maupun `wp-config.php`.
4. **Hapus Site Masih 1 Tahap Konfirmasi:**
   - Karena penghapusan site kini menghapus direktori file & SSL secara permanen, modal hapus wajib memiliki **2 tahap verifikasi** (Tahap 1: peringatan dampak ➔ Tahap 2: ketik ulang nama domain persis).

---

## 2. Blast-Radius & Caller Impact Matrix

| File In-Scope | Perubahan Utama | Callers Terverifikasi |
| :--- | :--- | :--- |
| `crates/proxy-mgr/src/installer.rs` | Pindahkan `tar`/validasi ke `tokio::task::spawn_blocking`, set grup `www-data` pada `wp-config.php` & `wp-content/` (non-dry-run), tambah preset `wordpress_update` (refresh tarball, ganti hanya core files, lindungi `wp-content/` & `wp-config.php`, baca `$wp_version`). | `apps/agentd/src/service.rs`, unit tests `proxy-mgr` |
| `crates/proxy-mgr/src/nginx.rs` | Selaraskan `php_sock` ke `/run/php/php{ver}-fpm.sock`; tambah pembersihan direktori site (`SEC-T04` canonical guard), SSL dir, dan reload Nginx pada `delete_site`. | `apps/agentd/src/service.rs`, unit tests `proxy-mgr` |
| `apps/agentd/src/service.rs` | Kirim `site_dir` (`base/<tenant>/<domain>`) ke `delete_site` agar seluruh file domain dibersihkan saat site dihapus. | `apps/panel-api/src/agent_client.rs` |
| `apps/panel-api/src/site_installer.rs` | Izinkan preset `"wordpress_update"` pada `POST /api/v1/sites/{id}/install-app` (tanpa auto-create DB baru). | `frontend/src/pages/SiteDetailPage.tsx` |
| `frontend/src/pages/SiteDetailPage.tsx` | Tambah tombol **"Update WordPress Core"** khusus site `wordpress` pada kartu 1-Click App Installer (menjaga `wp-content/` & `wp-config.php`). | `App.tsx` |
| `frontend/src/pages/SitesPage.tsx` | Upgrade modal hapus site menjadi **Verifikasi 2 Tahap** (Tahap 1: ringkasan dampak penghapusan file/vhost/SSL ➔ Tahap 2: input ketik ulang domain persis agar tombol *"Hapus Permanen"* aktif). | `App.tsx` |

---

## 3. Scope Lock

### ✅ In-Scope Whitelist (7 File)
1. `crates/proxy-mgr/src/installer.rs`
2. `crates/proxy-mgr/src/nginx.rs`
3. `apps/agentd/src/service.rs`
4. `apps/panel-api/src/site_installer.rs`
5. `frontend/src/pages/SiteDetailPage.tsx`
6. `frontend/src/pages/SitesPage.tsx`
7. `docs/plans/PLAN_20261206_WP_FIX_DELETE_AND_UPDATE.md` *(dokumen ini)*

### ⛔ Out-of-Scope (Frozen Boundary)
- `migrations/*`, `crates/db/*`
- `apps/panel-api/src/sites.rs` *(tetap 997 baris, `< 1000`)*
- `apps/panel-api/src/auth.rs`, `frontend/src/components/PasswordInput.tsx`, `SiteFileManager.tsx`

---

## 4. Work Breakdown Structure (WBS)

| Tiket | Agen | Deskripsi Pekerjaan | Kriteria Selesai |
| :-: | :--- | :--- | :--- |
| **W-01** | `@expert-developer` | `spawn_blocking` untuk `tar` di `installer.rs`, auto `chgrp www-data` (`wp-config.php` & `wp-content/`), dan selaraskan socket PHP-FPM di `nginx.rs` ke `/run/php/php{ver}-fpm.sock`. | `cargo test -p proxy-mgr` 100% PASS. |
| **W-02** | `@expert-developer` | Hapus direktori `/var/www/<tenant>/<domain>` (`SEC-T04`), folder SSL `cpanelrust/ssl/<domain>`, dan reload Nginx pada `delete_site`. | Hapus site membersihkan 100% file, vhost, dan SSL. |
| **W-03** | `@expert-developer` + `@ui-ux-engineer` | Tambah preset `wordpress_update` (refresh tarball, update core tanpa sentuh `wp-content/` & `wp-config.php`, kembalikan `$wp_version`) + tombol **"Update WordPress Core"** di `SiteDetailPage.tsx`. | Unit test memastikan `wp-content/` & `wp-config.php` utuh setelah update. |
| **W-04** | `@ui-ux-engineer` | Implementasi **Modal Hapus Site 2 Tahap** (Tahap 1: peringatan dampak; Tahap 2: ketik ulang nama domain persis) di `SitesPage.tsx`. | `npm test && npm run build` 0 error. |
| **W-05** | `@infra-engineer` + `@qa-engineer` | Build Linux `x86_64` & deploy ke Staging (`139.190.105.108`), uji E2E penuh: hapus `teswp.webmu.dev` (verifikasi 2 tahap & folder bersih) ➔ buat ulang + auto-install WP (0 `Error establishing a database connection`) ➔ uji **Update WordPress Core**. | Staging 100% PASS, **HARD STOP di Staging (Guardrail 1)**. |

---

## 5. Neighbor Regression Watchlist
1. **`delete_site` Path Safety (`SEC-T04`):** Wajib memvalidasi `tenant_name` & `domain` sebelum `remove_dir_all` — dilarang menghapus di luar `/var/www/<tenant>/<domain>` (atau `<config_base>/www/<tenant>/<domain>` saat dry-run).
2. **`wordpress_update` Data Preservation:** File kustom di `wp-content/` dan `wp-config.php` **wajib 100% utuh** sesudah update.
3. **File Modularity:** Seluruh file Rust & TSX tetap `< 1000` baris.

---

## 6. `[HANDOFF]`
- **Status:** `WAITING APPROVAL` (**Guardrail 2 — HARD STOP Pra-Eksekusi**).
- **Eksekusi Setelah Disetujui:** `W-01` ➔ `W-02` ➔ `W-03` ➔ `W-04` ➔ `W-05`.
