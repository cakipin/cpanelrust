# FIX_20261208_VPS_RAM_CPU_OPTIMIZATION

- **Tanggal:** 2026-12-08
- **Severity:** P2 (Optimasi RAM & CPU pada VPS `1 vCPU / 956 MiB RAM`)
- **Plan:** `docs/plans/PLAN_20261208_VPS_RAM_CPU_OPTIMIZATION.md`
- **Agen:** `@system-analyst` + `@infra-engineer` + `@expert-developer`
- **Status:** `DEPLOYED & VERIFIED ON VPS 139.190.105.108`

---

## 1. Perubahan Repo (`main`)
- [crates/db/src/lib.rs](file:///Users/cakiphin/projects/CPanelRust/crates/db/src/lib.rs): set `PgPoolOptions` ke `max_connections(4)`, `min_connections(1)`, `idle_timeout(60s)`.
- [crates/sys-os/src/metrics.rs](file:///Users/cakiphin/projects/CPanelRust/crates/sys-os/src/metrics.rs): tambah `OnceLock<Mutex<MetricsCache>>` untuk me-reuse objek `System` & `Disks` (cache disk 60 detik, hapus alokasi `System::new()` & sleep 200ms berulang).
- [apps/panel-api/src/main.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/main.rs): ubah interval sampler metrics background dari `10s` ➔ `30s`.
- [crates/proxy-mgr/src/nginx.rs](file:///Users/cakiphin/projects/CPanelRust/crates/proxy-mgr/src/nginx.rs): optimasi template pool PHP-FPM `pm.max_children = 4`, `pm.process_idle_timeout = 15s`.

## 2. Perubahan Konfigurasi VPS `139.190.105.108`
- **PHP-FPM:** `/etc/php/8.5/fpm/pool.d/www.conf` ➔ `pm = ondemand`, `max_children = 2`, `process_idle_timeout = 15s` (backup `/root/www.conf.bak`); `site-teswp.webmu.dev.conf` ➔ `max_children = 4`, `process_idle_timeout = 15s` (`php-fpm8.5 -t` sukses).
- **PostgreSQL:** `99-cpanelrust-lowram.conf` (`shared_buffers = 64MB`, `max_connections = 30`, `work_mem = 2MB`, `effective_cache_size = 192MB`).
- **MariaDB:** `99-cpanelrust-lowram.cnf` (`innodb_buffer_pool_size = 64M`, `key_buffer_size = 8M`, `max_connections = 40`, `table_open_cache = 256`, `tmp_table_size = 8M`, `max_heap_table_size = 8M`).
- **Systemd & Swap:** mask `fwupd.service`, limit `journald` `SystemMaxUse=64M`, aktifkan `cpanelrust-zram.service` (256 MB `zstd` priority `100`), dan `/etc/sysctl.d/99-cpanelrust-vm.conf` (`vm.swappiness=20`, `vm.vfs_cache_pressure=50`).

## 3. Hasil Pengukuran Before vs After
- **Swap Disk Terpakai (`/swapfile`):** **276.5 MB ➔ 119.7 MB** (-56.7%), plus **`256 MB zram0`** aktif (`priority 100`).
- **Worker Idle PHP-FPM `www`:** 2 proses idle (`~27.4 MB`) + `fwupd` (`~20 MB`) ➔ **0 MB**.
- **Memory Cap DB:** PostgreSQL `shared_buffers` `128M` ➔ `64M`, `max_connections` `100` ➔ `30`; MariaDB `key_buffer_size` `128M` ➔ `8M`, `innodb_buffer_pool_size` `128M` ➔ `64M`.
- **Verifikasi Kode & Live:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test`, semua 9 service `active`, `/healthz` = `{"status":"ok"}`, `teswp.webmu.dev` = `200`, `tesnode.webmu.dev` = `200`.
