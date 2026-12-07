# Action Plan & Scope: Multi-PHP Manager (5.6 – 8.5) & Live WordPress Staging Fix

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` *(Multi-PHP 5.6–8.5 + PHP Manager UI terpasang di staging `139.190.105.108`; `http://teswp.webmu.dev` live merender `WordPress › Installation` dengan PHP 8.5 FPM + MariaDB nyata)*

## Tiket WBS
- **P-01:** Perluas `validate_php_version` (`5.6`, `7.4`, `8.0`, `8.1`, `8.2`, `8.3`, `8.4`, `8.5`) di `crates/domain/src/site.rs` + selector UI di `SitesPage.tsx` & `SiteDetailPage.tsx` (label Legacy EOL untuk `5.6`/`7.4`).
- **P-02:** Tambah `rpc ListPhpVersions` & `rpc InstallPhpVersion` di `agent.proto`, `apps/agentd/src/php_mgr.rs` + `service.rs`, `apps/panel-api/src/{agent_client.rs,admin.rs,main.rs}` (`GET /api/v1/admin/php-versions`, `POST /api/v1/admin/php-versions/{ver}/install`).
- **P-03:** Tambah kartu **PHP-FPM Versions & Monitoring (`5.6` – `8.5`)** di `AdminAreaPage.tsx` (tab Instance & Services) + `frontend/src/api.ts`.
- **P-04:** Perbarui `deploy/install.sh` untuk memasang `php-fpm`, `php-mysql`, ekstensi WP standar, dan `include /var/lib/cpanelrust/agent/nginx/sites-enabled/*.conf;`.
- **P-05:** Deploy ke Staging (`139.190.105.108`), pasang `php8.5-fpm` + `php8.5-mysql`, aktifkan Nginx sites include, sinkronkan `teswp.webmu.dev`, dan verifikasi live WordPress (`/wp-admin/install.php`).
