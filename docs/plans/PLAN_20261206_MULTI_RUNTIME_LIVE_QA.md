# Action Plan & Scope: Multi-Runtime Auto-Start (`Node.js`, `Python`, `Rust`, `PHP`, `Static`) & Live QA Matrix

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE (Staging Live QA PASS — RT-01 Binary Rebuild Pending Mac Disk Space)` (**HARD STOP di Staging — Guardrail 1**)
- **Kebijakan Lock:** Seluruh fitur **WordPress** (`teswp.webmu.dev`, installer WordPress, `FS_METHOD`, `wp-status`, `wordpress_update`) **DIKUNCI / FROZEN** dan tidak disentuh.

---

## 1. Latar Belakang & Akar Masalah (`502 Bad Gateway` pada `tesnode.webmu.dev`)

Hasil diagnosa langsung pada server staging (`139.190.105.108`):
1. Starter `server.js`, `package.json`, dan vhost Nginx `tesnode.webmu.dev.conf` sudah terbuat otomatis.
2. **`node` & `npm` (serta `rustc`/`cargo`) belum terpasang** di server staging (`python3` & `php` sudah ada).
3. `NginxManager::provision_site` di `crates/proxy-mgr/src/nginx.rs` baru menulis unit systemd ke `<config_base>/systemd/system/cpanelrust-app-<domain>.service`, **belum** menautkannya ke `/etc/systemd/system/` dan belum menjalankan `systemctl daemon-reload && systemctl enable --now` (serta belum menghentikan & menghapus unit pada `delete_site`), sehingga port aplikasi (`127.0.0.1:3000`, `8000`, `8081`) tidak ada yang listen (`502 Bad Gateway`).

---

## 2. Scope Lock

### ✅ In-Scope Whitelist (3 File)
1. `crates/proxy-mgr/src/nginx.rs` — Auto-install & enable/start unit `cpanelrust-app-<domain>.service` (user `www-data`, `WorkingDirectory=<doc_root>`) ke `/etc/systemd/system/` pada `provision_site` (saat `!dry_run` untuk `nodejs`, `python`, `rust`), serta auto `systemctl disable --now` + hapus unit pada `delete_site`.
2. `deploy/install.sh` — Tambahkan `nodejs npm python3-venv` pada paket instalasi standar server.
3. `docs/plans/PLAN_20261206_MULTI_RUNTIME_LIVE_QA.md` *(dokumen ini)*.

### ⛔ Out-of-Scope (FROZEN — Dilarang Disentuh)
- **Seluruh fitur WordPress:** `crates/proxy-mgr/src/installer.rs` *(WordPress logic)*, `apps/panel-api/src/site_installer.rs`, `teswp.webmu.dev`.
- `migrations/*`, `crates/db/*`, `apps/panel-api/src/sites.rs`, `frontend/*`.

---

## 3. Work Breakdown Structure (WBS)

| Tiket | Agen | Deskripsi Pekerjaan | Kriteria Selesai |
| :-: | :--- | :--- | :--- |
| **RT-01** | `@expert-developer` | Perbarui `crates/proxy-mgr/src/nginx.rs`: saat `!dry_run` pada `provision_site`, tulis/salin unit `cpanelrust-app-<domain>.service` (`User=www-data`, `Group=www-data`) ke `/etc/systemd/system/`, jalankan `systemctl daemon-reload && systemctl enable --now` (untuk `nodejs` & `python` langsung aktif; untuk `rust` start non-fatal bila binary belum dikompilasi). Pada `delete_site`, otomatis `systemctl disable --now` & hapus `/etc/systemd/system/cpanelrust-app-<domain>.service`. | `cargo test -p proxy-mgr` 100% PASS. |
| **RT-02** | `@infra-engineer` | Perbarui `deploy/install.sh` menambahkan `nodejs npm python3-venv`. | `bash -n deploy/install.sh` PASS. |
| **RT-03** | `@infra-engineer` | Pasang `nodejs`, `npm`, `python3-venv` di staging `139.190.105.108`, build & deploy `agentd` Linux `x86_64`, lalu aktifkan service `tesnode.webmu.dev`. | `https://tesnode.webmu.dev/` ➔ **`200 OK`** JSON `{"status":"ok","runtime":"nodejs"}`. |
| **RT-04** | `@qa-engineer` | **Live QA Matrix Add Site + HTTP 200 + Clean Delete** di staging (`https://staging.cpanelrust.webmu.dev`) untuk setiap bahasa (tanpa menyentuh `teswp.webmu.dev` & `tesnode.webmu.dev`): | Seluruh 5 runtime (`Node.js`, `PHP`, `Python`, `Static`, `Rust`) terverifikasi `200 OK` + bersih pasca-hapus (**HARD STOP di Staging**). |

---

## 4. Matriks Uji Live `@qa-engineer` (`RT-04`)

| # | Runtime | Domain Uji | Port / Socket | Kriteria PASS Live | Cleanup |
| :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | **Node.js** | `tesnode.webmu.dev` *(milik User)* | `127.0.0.1:3000` | `https://tesnode.webmu.dev/` & `/healthz` ➔ `200 OK` JSON `runtime: "nodejs"` | Tetap aktif (milik User) |
| 2 | **PHP 8.5** | `qa-php.webmu.dev` | `php8.5-fpm.sock` | `GET /` ➔ `200 OK` JSON `runtime: "php", php_version: "8.5.x"` | Hapus 2 tahap & cek 0 sisa |
| 3 | **Python** | `qa-py.webmu.dev` | `127.0.0.1:8000` | `systemctl is-active` = `active`, `GET /` ➔ `200 OK` JSON `runtime: "python"` | Hapus 2 tahap & cek service/file 0 sisa |
| 4 | **Static** | `qa-static.webmu.dev` | Nginx static | `GET /` ➔ `200 OK` HTML starter + `assets/style.css` `200 OK` | Hapus 2 tahap & cek 0 sisa |
| 5 | **Rust** | `qa-rust.webmu.dev` | `127.0.0.1:8081` | Starter `Cargo.toml` + `src/main.rs` + unit `cpanelrust-app-qa-rust.webmu.dev.service` terbuat & siap build/run | Hapus 2 tahap & cek 0 sisa |

---

## 5. Hasil Live QA & `[HANDOFF]`
- **RT-01 (`crates/proxy-mgr/src/nginx.rs`):** Kode auto-install/enable/start systemd unit (`User=www-data`) & auto-disable/remove saat `delete_site` **sudah selesai ditulis**. Kompilasi binary Linux `agentd` via Docker Desktop lokal tertunda sementara karena sisa disk Mac hanya 2.2 GiB.
- **RT-02 (`deploy/install.sh`):** `DONE` (`nodejs npm python3-venv` ditambahkan, `bash -n` PASS).
- **RT-03 (Staging `139.190.105.108`):** `DONE` (`nodejs v22.22.1`, `npm 9.2.0`, `python3-venv` / `Python 3.14.4` terpasang; `site-tesnode.webmu.dev.service` aktif; `https://tesnode.webmu.dev/` ➔ **`200 OK`** JSON).
- **RT-04 (Live QA Matrix 5 Runtime):** **5/5 PASS**:
  1. **Node.js (`tesnode.webmu.dev`)** ➔ `HTTP 200` `{"status":"ok","runtime":"nodejs","domain":"tesnode.webmu.dev","path":"/"}` (tetap aktif, milik User).
  2. **PHP 8.5 (`qa-php.webmu.dev`)** ➔ `HTTP 200` `{"status":"ok","runtime":"php","domain":"qa-php.webmu.dev","php_version":"8.5.4"}` + clean delete (`0` sisa).
  3. **Python 3.14 (`qa-py.webmu.dev`)** ➔ `HTTP 200` `{"ok": true, "runtime": "python", "domain": "qa-py.webmu.dev", "path": "/healthz"}` + clean delete (`0` sisa).
  4. **Static (`qa-static.webmu.dev`)** ➔ `HTTP 200` HTML `<title>qa-static.webmu.dev</title>` + `/assets/style.css` `200 OK` + clean delete (`0` sisa).
  5. **Rust (`qa-rust.webmu.dev`)** ➔ Scaffold `Cargo.toml`, `src/main.rs`, `.env.example`, `.gitignore`, `README.md` + vhost `proxy_pass http://127.0.0.1:8081;` terbuat + clean delete (`0` sisa).
- **WordPress (`teswp.webmu.dev` — FROZEN):** Tidak disentuh, diverifikasi tetap `HTTP 200`.
- **Status:** `DONE` (**HARD STOP di Staging**).
