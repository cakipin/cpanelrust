# FIX/FEATURE: Kontrol Runtime Node.js Terisolasi via `agentd` (Tanpa Membuka SSH Shell User Site)

- **Tanggal:** 2026-12-23
- **Severity:** Enhancement / Security Hardening
- **Plan / Tiket:** `docs/plans/PLAN_20261223_NODEJS_RUNTIME_CONTROL.md`
- **Agen:** `@expert-developer`, `@ui-ux-engineer`, `@qa-engineer`, `@security-auditor`
- **Status:** `IMPLEMENTED_LOCAL (WBS-7 Deploy VPS menunggu instruksi User)`

---

## 1. Gejala / Kebutuhan *(Before)*
Akun SSH/SFTP per site (`site_*`) di CPanelRust terkunci sebagai `internal-sftp` (`/usr/sbin/nologin`) sehingga pemilik site Node.js tidak dapat me-restart aplikasi atau menjalankan `npm install` sendiri tanpa akses SSH admin host.

## 2. Desain Solusi & Akar Arsitektur
- **Isolasi SFTP tetap terkunci (`0% diff` pada `apps/agentd/src/sftp_mgr.rs`).**
- Menambahkan kontrol runtime terisolasi melalui **`agentd`** (`site-<domain>.service`) yang dapat diakses pemilik site / admin dari halaman **Detail Site**:
  - `GET /api/v1/sites/{id}/runtime/status`
  - `POST /api/v1/sites/{id}/runtime/action` (`"start" | "restart" | "stop" | "install_deps"`)

## 3. Ringkasan Perubahan (Surgical Diff)
| File | Perubahan |
| :--- | :--- |
| `crates/proto/proto/agent.proto` | Tambah pesan & 2 RPC baru: `SiteRuntimeStatus`, `SiteRuntimeAction`. |
| `apps/agentd/src/runtime_ops.rs` *(NEW, 453 baris)* | Validasi `domain`, `doc_root` (`canonicalize` wajib di bawah `/var/www/`), enum `action`, lock paralel per site (`OnceLock`), timeout `90s`, output cap `16 KB`, `npm install --omit=dev --ignore-scripts --no-audit --no-fund` sebagai `www-data`, zero shell (`Command::new`). |
| `apps/agentd/src/main.rs` | Deklarasi `mod runtime_ops;`. |
| `apps/agentd/src/service.rs` | Delegasi tipis RPC `site_runtime_status` & `site_runtime_action` ke `runtime_ops.rs` + import proto. |
| `apps/panel-api/src/agent_client.rs` | Wrapper gRPC `site_runtime_status` (timeout `15s`) & `site_runtime_action` (timeout `110s`). |
| `apps/panel-api/src/site_runtime.rs` *(NEW, 138 baris)* | Endpoint REST dengan `load_authorized_site` (anti-IDOR tenant isolation), strict enum (`deny_unknown_fields`), audit log `site.runtime.<action>`. |
| `apps/panel-api/src/main.rs` | Registrasi 2 route `/sites/{id}/runtime/status` & `/sites/{id}/runtime/action`. |
| `frontend/src/api.ts` | Tambah `siteRuntimeStatus()` & `siteRuntimeAction()` + interface TypeScript. |
| `frontend/src/components/SiteRuntimeControlCard.tsx` *(NEW, 283 baris)* | Kartu kontrol runtime dengan 4 UI States, Semantic Tokens Dark/Light, In-System confirmation modal (`stop` & `install_deps`), log output scrollable. |
| `frontend/src/pages/SiteDetailPage.tsx` | Render `<SiteRuntimeControlCard />` khusus `site.runtime_type === "nodejs"`. |

## 4. Bukti Verifikasi & Keamanan *(After)*
- **`cargo test -p agentd -p panel-api`:** PASS (`agentd`: `22 passed, 0 failed`, `panel-api`: `16 passed, 0 failed`).
- **`cargo clippy -p agentd -p panel-api --all-targets -- -D warnings`:** PASS (`0 warning`, `0 error`).
- **`cd frontend && npm run build` (`tsc --noEmit && vite build`):** PASS (`0 error`, `dist/assets/index-ByOf7A62.js`).
- **Modularitas & Native Alerts:** Semua file baru `< 500` baris, `SiteDetailPage.tsx` = `839` baris (`< 1000`), `0` pemanggilan `alert()`/`confirm()`/`prompt()`.
- **Security Self-Check (`7/7`):** **SAFE**
  1. Auth & Tenant Isolation: `load_authorized_site(&st.pool, &s, id, require_write)` + `gateway.verify(uid, envelope)`.
  2. Injection / Zero Shell: `Command::new` langsung, `deny_unknown_fields`, strict enum allowlist, `canonicalize` `/var/www/` jail, `domain` DNS validation.
  3. Secret & PII: `env_clear()` saat jalankan `npm`, tidak mencetak env/secret ke log.
  4. State Integrity: `OnceLock` per-site concurrency lock + audit log setiap aksi.
  5. Edge/Cookie/CORS: Tidak melemahkan headers atau session.
  6. Dangerous Sinks: `0` `sh -c`/`bash -c`/`eval()`/`dangerouslySetInnerHTML`, wajib `--ignore-scripts` pada `npm install`.
  7. Verdict: **PASS (0 Critical/High)**.

## 5. Temuan QA Live & Patch P1 (Cache Dir `EACCES`)
- **Gejala:** Pada VPS, `agentd` berjalan sebagai `root`. Saat `std::fs::create_dir_all("/tmp/cpanelrust-npm-cache")` dijalankan, folder cache dimiliki `root:root` (`0755`) sehingga proses `npm` yang berjalan sebagai `www-data` mendapat `Permission denied` (`EACCES`) saat mengunduh dependensi nyata.
- **Perbaikan (`apps/agentd/src/runtime_ops.rs`):**
  - Mengganti `/tmp/cpanelrust-npm-cache` ke **`/var/cache/cpanelrust-npm`** (terisolasi dari `/tmp` publik, mencegah symlink attack).
  - Menambahkan helper `ensure_www_data_cache_dir(path, uid, gid)` yang membuat folder, menerapkan `chmod 0700`, dan `chown www-data:www-data` secara eksplisit (tanpa menelan error).
  - Mengarahkan `HOME` ke `/var/cache/cpanelrust-npm`.
- **Bukti Verifikasi Live (VPS `139.190.105.108`):**
  - `cargo test -p agentd` → **22 passed, 0 failed**.
  - `cargo clippy -p agentd --all-targets -- -D warnings` → **0 warning, 0 error**.
  - `cargo zigbuild --release --target x86_64-unknown-linux-gnu -p agentd` → **PASS**, deployed dengan snapshot `/usr/local/bin/agentd.bak-pre-cachefix`.
  - `drwx------ 2 www-data www-data /var/cache/cpanelrust-npm`.
  - Uji nyata `npm install` paket **`ms@2.1.3`** sebagai **`www-data`** (`--omit=dev --ignore-scripts --no-audit --no-fund`) → **`added 1 package in 450ms`**, `node_modules/ms` & `_cacache/{content-v2,index-v5}` tertulis oleh `www-data`.
  - Semua 7 service VPS `active` (`cpanelrust-agentd`, `cpanelrust-api`, `nginx`, `postgresql`, `mariadb`, `ssh`, `ssh.socket`).
  - Live HTTPS Neighbor Sweep: `cpanelrust.webmu.dev` (`HTTP 200`), `nodejs.webmu.dev` (`HTTP 200`), `wp-cpanelrust.webmu.dev` (`HTTP 200`).
- **Belum Diverifikasi:** Klik tombol UI terautentikasi penuh (membutuhkan kredensial/2FA admin di browser).
