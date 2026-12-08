# PLAN_20261208_VPS_RAM_CPU_OPTIMIZATION

- **Tanggal:** 2026-12-08
- **Target VPS:** `139.190.105.108` (`1 vCPU`, `956 MiB RAM`, `2 GB /swapfile`, Docker + MariaDB + PostgreSQL + PHP 8.5 FPM + Node + Redis + CPanelRust)
- **Agen:** `@system-analyst` + `@infra-engineer` + `@task-planner`
- **Status:** `DONE (DEPLOYED & BENCHMARKED ON VPS 139.190.105.108)`

---

## 1. Hasil Profiling Nyata (Before)
- **CPU:** `1 vCPU` (load average `0.10, 0.06, 0.07` — ringan saat idle, lonjakan terjadi saat metrics polling / I/O swap / backup).
- **RAM:** `358 MB used / 956 MB total` + **`276.5 MB /swapfile` (disk)** terpakai!
- **Pemakan RAM & CPU terbesar yang bisa dioptimasi aman:**
  1. **PostgreSQL Pool + Config (~147 MB RSS + 7 koneksi idle @ ~21 MB):** `crates/db/src/lib.rs` memakai `max_connections(10)` tanpa `idle_timeout`, ditambah default `shared_buffers = 128MB` & `max_connections = 100`.
  2. **MariaDB Memory Ceiling (`~49.6 MB` saat ini, tapi `key_buffer_size = 128M` + `innodb_buffer_pool_size = 128M` = 256 MB cap):** MyISAM `key_buffer_size = 128M` terbuang karena WordPress memakai InnoDB.
  3. **PHP-FPM Pool Bawaan `www.conf` (~27.4 MB idle sia-sia):** berjalan `pm = dynamic` (`start_servers = 2`) padahal site sudah memakai pool `ondemand` sendiri (`site-*.conf`).
  4. **`fwupd.service` (~20 MB RSS):** daemon update firmware hardware berjalan idle di KVM cloud VPS tanpa manfaat.
  5. **Disk Swap (`276 MB` di `/swapfile`, `swappiness=60`) tanpa `zram`:** modul kernel `zram.ko.zst` tersedia; memindahkan swap panas ke `zram` (RAM terkompresi) mengurangi disk I/O wait di 1 vCPU.
  6. **Metrics Collector (`crates/sys-os/src/metrics.rs` + `apps/panel-api/src/main.rs`):** setiap 10 detik terus-menerus membuat `System::new()` + `sleep(200ms)` + scan `Disks` walaupun tidak ada user yang membuka Dashboard.

---

## 2. Work Breakdown & Scope File

### A. Scope Kode Repo (In-Scope — 4 File)
| # | File | Perubahan Spesifik | Estimasi Dampak |
|---|---|---|---|
| 1 | [crates/db/src/lib.rs](file:///Users/cakiphin/projects/CPanelRust/crates/db/src/lib.rs) | Set `PgPoolOptions`: `max_connections(4)`, `min_connections(1)`, `idle_timeout(Some(Duration::from_secs(60)))`. | Hemat **~80–100 MB RAM** koneksi idle PostgreSQL. |
| 2 | [crates/sys-os/src/metrics.rs](file:///Users/cakiphin/projects/CPanelRust/crates/sys-os/src/metrics.rs) + [apps/panel-api/src/main.rs](file:///Users/cakiphin/projects/CPanelRust/apps/panel-api/src/main.rs) | Reuse instance `System` & `Disks` (`OnceLock<Mutex<...>>`) tanpa alokasi berulang & hapus sleep 200ms berulang; ubah interval ticker ke **30 detik**. | Kurangi **~66% CPU/syscall** background. |
| 3 | [crates/proxy-mgr/src/nginx.rs](file:///Users/cakiphin/projects/CPanelRust/crates/proxy-mgr/src/nginx.rs) | Optimasi template PHP-FPM `pm.max_children = 4` dan `pm.process_idle_timeout = 15s`. | Worker PHP idle cepat lepas RAM. |

### B. Scope Konfigurasi VPS `139.190.105.108` (Non-Destruktif, Aman untuk `teswp`/`tesnode`)
1. **PHP-FPM `/etc/php/8.5/fpm/pool.d/www.conf`:** ubah ke `pm = ondemand`, `pm.max_children = 2`, `pm.process_idle_timeout = 15s` (hemat **~27 MB**).
2. **PostgreSQL `/etc/postgresql/18/main/conf.d/99-cpanelrust-lowram.conf`:** `shared_buffers = 64MB`, `max_connections = 30`, `work_mem = 2MB`, `effective_cache_size = 192MB` (hemat **~64 MB**).
3. **MariaDB `/etc/mysql/mariadb.conf.d/99-cpanelrust-lowram.cnf`:** `innodb_buffer_pool_size = 64M`, `key_buffer_size = 8M`, `max_connections = 40`, `tmp_table_size = 8M`, `max_heap_table_size = 8M` (hemat ceiling **~180 MB**).
4. **Systemd & Swap (`fwupd`, `zram`, `journald`):**
   - `systemctl mask --now fwupd.service` (hemat **~20 MB**).
   - Aktifkan `zram` 256 MB (`zstd`, priority `100`) + `/etc/sysctl.d/99-cpanelrust-vm.conf` (`vm.swappiness=20`, `vm.vfs_cache_pressure=50`).
   - `journald`: `SystemMaxUse=64M` (`/etc/systemd/journald.conf.d/99-limit.conf`).

### Out-of-Scope
- Tidak mematikan `dockerd`/`redis-server` karena sedang dipakai aktif (`cr_tes_tesdocker_app` & WordPress/panel).
- Tidak menyentuh skema DB atau data `/var/www`.

---

## 3. Verifikasi Rencana
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Deploy `agentd` + `panel-api` + config VPS, lalu ukur ulang `free -m`, `swapon --show`, `ps`, `systemctl is-active` semua 8 service, serta pastikan `https://cpanelrust.webmu.dev/healthz`, `https://teswp.webmu.dev/`, dan `https://tesnode.webmu.dev/` tetap `HTTP 200`.
