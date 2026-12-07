# Action Plan & Scope: WordPress Direct Filesystem (`FS_METHOD`) & 64 MB Plugin/Theme Upload

- **Tanggal:** 2026-12-06
- **Jalur:** `FAST TRACK`
- **Status:** `DONE` *(FS_METHOD direct + wp-content www-data + client_max_body_size 64m terpasang permanen di agentd & diterapkan langsung ke teswp.webmu.dev)*

## Tiket WBS
- **WP-FS-01:** Tambah `define( 'FS_METHOD', 'direct' );` di `render_wp_config()` + buat `wp-content/{uploads,upgrade}` dan `chown -R www-data:www-data wp-content/` di `crates/proxy-mgr/src/installer.rs` (sambil menjaga `wp-config.php` `root:www-data` `0640`).
- **WP-FS-02:** Tambah `client_max_body_size 64m;` pada template vhost Nginx di `crates/templates/src/lib.rs` untuk runtime `wordpress` & `php`.
- **WP-FS-03:** Build & deploy `agentd` Linux `x86_64` ke Staging (`139.190.105.108`) dan terapkan langsung ke `teswp.webmu.dev` agar install/upload plugin & theme langsung aktif tanpa prompt FTP.
