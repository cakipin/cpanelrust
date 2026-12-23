# PLAN: Kontrol Runtime Node.js Terisolasi via `agentd` (Tanpa Membuka SSH Shell User Site)

- **Tanggal:** 2026-12-23
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah kontrak RPC gRPC baru (`agent.proto`), endpoint REST API baru (`panel-api`), eksekusi proses terkontrol di host (`agentd`), serta komponen UI baru (`frontend`). Menyentuh batas keamanan eksekusi proses di VPS multi-tenant (> 3 file).
- **Confidence Score:** `0.95`
- **Status:** `WAITING_APPROVAL` *(Guardrail 2: DILARANG menyentuh kode aplikasi sebelum disetujui User)*

---

## 1. Latar Belakang & Prinsip Keamanan

Saat ini akun SSH/SFTP per site (`site_*`) di CPanelRust **sengaja dikunci** sebagai akun non-shell `internal-sftp` (`/usr/sbin/nologin`) pada `apps/agentd/src/sftp_mgr.rs` dan `crates/proxy-mgr/src/nginx.rs#L81`. Runtime Node.js dijalankan oleh `systemd` unit `site-<domain>.service` (`/usr/bin/node server.js` pada `127.0.0.1:<port>`) dengan user `www-data` (`crates/proxy-mgr/src/nginx.rs#L332-L368`).

**Tujuan:** Memberikan kemampuan kepada pemilik site / admin untuk mengecek status, **Start / Restart / Stop**, dan menjalankan **`npm install` aman** langsung dari halaman **Detail Site** melalui `agentd` — **tanpa pernah membuka akses bash/SSH shell** kepada user site `site_*`.

### Pelajaran dari Riwayat Error & Audit Pra-Rencana (`sop-scope-enforcer` Gate 1)
1. **Batas Modularitas `< 1.000` baris (Gate 2.5):**
   - `apps/agentd/src/service.rs`: **1.622 baris** (sudah `>= 1.000`) → Logika baru **WAJIB** diletakkan di modul terpisah `apps/agentd/src/runtime_ops.rs`. Edit pada `service.rs` hanya berupa *dispatch* gRPC tipis.
   - `frontend/src/api.ts`: **1.048 baris** (sudah `>= 1.000`) → Hanya tambah 2 wrapper API tipis minimal (atau type helper terpisah bila diperlukan).
   - `frontend/src/pages/SiteDetailPage.tsx`: **833 baris** (`>= 800` WARN) → UI kontrol runtime **WAJIB** dipisah ke komponen baru `frontend/src/components/SiteRuntimeControlCard.tsx` agar `SiteDetailPage.tsx` tetap `< 1.000` baris.
2. **Zero Native Alerts (`ERR-006`):** Audit `SiteDetailPage.tsx` = `0` pemanggilan `alert(`/`confirm(`/`prompt(`. Komponen baru wajib memakai In-System Modal/Toast.
3. **Anti-RCE & Anti-OOM (VPS 1 vCPU / 956 MiB RAM):**
   - Dilarang `sh -c`; gunakan `Command::new("/usr/bin/npm")` / `Command::new("systemctl")` dengan argumen array tervalidasi.
   - Wajib `--ignore-scripts --omit=dev --no-audit --no-fund` saat `npm install` agar script `postinstall` berbahaya tidak bisa dieksekusi.
   - Wajib **timeout 90 detik** + **concurrency lock per site** agar build/install tidak menghabiskan RAM VPS.
   - Wajib validasi **tenant ownership** (`site.tenant_id == session.tenant_id` untuk non-`SystemAdmin`) — anti-IDOR!
4. **Isolasi Akun SFTP Tetap Terkunci:** `apps/agentd/src/sftp_mgr.rs` adalah **Out-of-Scope** (`0% diff`).

---

## 2. Blast-Radius & Caller Impact Matrix

| Simbol / File | Callers / Consumers (`rg`) | Dampak & Jaminan Kontrak |
| :--- | :--- | :--- |
| `crates/proto/proto/agent.proto` | `apps/agentd/src/service.rs`, `apps/panel-api/src/agent_client.rs` | Tambah 2 RPC baru (`SiteRuntimeStatus`, `SiteRuntimeAction`); RPC lama (`RestartService`, `ProvisionSite`, dll.) **0% berubah**. |
| `apps/agentd/src/service.rs` | `apps/agentd/src/main.rs` | Tambah handler delegasi ke `runtime_ops.rs`. Signature RPC lama tidak berubah. |
| `apps/panel-api/src/main.rs` | Router HTTP Axum (`panel-api`) | Tambah 2 route baru di bawah `/api/v1/sites/{id}/runtime/*`. Route `/sites/{id}/*` lama tidak tersentuh. |
| `frontend/src/pages/SiteDetailPage.tsx` | `frontend/src/pages/SitesPage.tsx#L208` | Props `SiteDetailPage` tidak berubah; kartu `SiteRuntimeControlCard` hanya dirender jika `site.runtime_type === "nodejs"`. |
| `frontend/src/api.ts` | Halaman frontend lainnya | Tambah fungsi baru `siteRuntimeStatus()` & `siteRuntimeAction()` tanpa mengubah signature fungsi lama. |

---

## 3. Scope File

### In-Scope Whitelist
1. `crates/proto/proto/agent.proto` — tambah pesan & RPC `SiteRuntimeStatus`, `SiteRuntimeAction`.
2. `apps/agentd/src/runtime_ops.rs` *(NEW)* — logika aman status `systemd`, `start`/`restart`/`stop`, dan `npm install --omit=dev --ignore-scripts --no-audit --no-fund` (validasi domain, canonicalize `doc_root`, timeout 90s, concurrency lock, output cap 16 KB, run as `www-data`, zero shell).
3. `apps/agentd/src/main.rs` — deklarasi `mod runtime_ops;`.
4. `apps/agentd/src/service.rs` — delegasi tipis RPC `site_runtime_status` & `site_runtime_action` ke `runtime_ops.rs`.
5. `apps/panel-api/src/agent_client.rs` — wrapper gRPC `site_runtime_status` & `site_runtime_action`.
6. `apps/panel-api/src/site_sec.rs` *(atau modul baru `apps/panel-api/src/site_runtime.rs`)* — endpoint REST `GET /api/v1/sites/{id}/runtime/status` & `POST /api/v1/sites/{id}/runtime/action` (RBAC tenant isolation, Zod/serde strict enum, audit log).
7. `apps/panel-api/src/main.rs` — registrasi 2 route baru di bawah `/api/v1/sites/{id}/runtime/*`.
8. `frontend/src/api.ts` — 2 fungsi client API + interface response ringan.
9. `frontend/src/components/SiteRuntimeControlCard.tsx` *(NEW)* — UI status runtime, tombol Start/Restart/Stop, tombol `npm install` (dengan konfirmasi In-System Modal), log output scrollable, 4 UI States (`Loading`, `Empty`, `Error`, `Success`), Semantic Tokens Dark/Light.
10. `frontend/src/pages/SiteDetailPage.tsx` — render `<SiteRuntimeControlCard />` khusus untuk site `runtime_type === "nodejs"`.
11. `docs/fixes/FIX_20261223_NODEJS_RUNTIME_CONTROL.md` *(NEW, saat tahap QA/selesai — Guardrail 12)*.

### Out-of-Scope Frozen Boundary (`0% diff`)
- `apps/agentd/src/sftp_mgr.rs` — isolasi SFTP/SSH `internal-sftp` tetap terkunci mutlak.
- `crates/proxy-mgr/src/nginx.rs` — template vhost & systemd unit existing tidak dirombak.
- `crates/db/migrations/*` — **tidak ada perubahan skema database** pada fase ini.
- `crates/sys-os/src/security_suite.rs` — konfigurasi SSH port & auto-ban tidak disentuh.
- Situs tenant WordPress (`wp-cpanelrust.webmu.dev`) & `cpanelrust` control-plane auth/cloudflare.

---

## 4. Kontrak API & Keamanan

### `GET /api/v1/sites/{id}/runtime/status`
- **Auth:** Session valid + RBAC (`SystemAdmin` atau `TenantAdmin`/`SiteOwner` yang memiliki `site.tenant_id`).
- **Response `200 OK`:**
  ```json
  {
    "site_id": "uuid",
    "domain": "tesnode.webmu.dev",
    "runtime_type": "nodejs",
    "service_name": "site-tesnode.webmu.dev.service",
    "active_state": "active",
    "proxy_port": 3000,
    "has_package_json": true
  }
  ```

### `POST /api/v1/sites/{id}/runtime/action`
- **Auth:** Session valid + RBAC kepemilikan site + CSRF/Origin check existing.
- **Request Body (strict enum):**
  ```json
  { "action": "restart" }
  ```
  Nilai `action` yang diizinkan: `"start" | "restart" | "stop" | "install_deps"`.
- **Guardrails `install_deps` di `agentd`:**
  - `runtime_type == "nodejs"`, `package.json` wajib ada di `doc_root`.
  - `doc_root` di-canonicalize dan wajib berada di dalam `/var/www/`.
  - User eksekusi: `www-data` (tanpa privilege root).
  - Argumen tetap: `["install", "--omit=dev", "--ignore-scripts", "--no-audit", "--no-fund"]`.
  - Timeout keras `90s`, concurrency lock per `site_id`, log output maksimal `16 KB`.
- **Audit Log:** Catat `site.runtime.<action>` beserta `user_id`, `site_id`, `domain`, dan status hasil.

---

## 5. Matriks Tiket WBS per Subagent

| ID | Agen Spesialis | Deskripsi Tugas | Status |
| :--- | :--- | :--- | :--- |
| **WBS-1** | `@system-analyst` | Finalisasi kontrak gRPC/REST & verifikasi matrix RBAC kepemilikan site. | `DONE` *(dalam plan ini)* |
| **WBS-2** | `@expert-developer` | Tambah RPC `SiteRuntimeStatus` & `SiteRuntimeAction` di `agent.proto`, buat `apps/agentd/src/runtime_ops.rs` + unit test (validasi domain, path traversal, enum ketat, flag `--ignore-scripts`). | `DONE` |
| **WBS-3** | `@expert-developer` | Wire endpoint REST di `panel-api` (`agent_client.rs`, `site_runtime.rs`, `main.rs`) dengan RBAC tenant isolation & audit log. | `DONE` |
| **WBS-4** | `@ui-ux-engineer` | Buat `frontend/src/components/SiteRuntimeControlCard.tsx` (4 UI States, Semantic Tokens Dark/Light, tanpa `alert()`/`confirm()`) & pasang di `SiteDetailPage.tsx` khusus `nodejs`. | `DONE` |
| **WBS-5** | `@qa-engineer` | `cargo test`, `cargo clippy -- -D warnings`, `npm run build`, Neighbor Regression Sweep, & uji adversarial (non-owner IDOR `403`, invalid action `400`, path traversal, timeout lock). | `DONE` *(local static/unit; live VPS di WBS-7)* |
| **WBS-6** | `@security-auditor` | Audit 7-poin `git diff`, verifikasi anti-RCE (`--ignore-scripts`, zero shell, run as `www-data`), anti-IDOR, dan terbitkan `[SECURITY-REPORT]`. | `DONE` |
| **WBS-7** | `@infra-engineer` | Build release `x86_64` (`cargo zigbuild`), snapshot binary lama VPS (`/usr/local/bin/cpanelrust-*.bak`), deploy ke Staging/VPS, smoke test `tesnode.webmu.dev` + neighbor sites, & **Hard Stop**. | `DONE` |

---

## 6. Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Tab Files / File Manager** pada `SiteDetailPage.tsx` (buka daftar file, baca, simpan).
2. **Tab Security & SFTP Users** pada `SiteDetailPage.tsx` (pastikan user `site_*` tetap `internal-sftp` / `nologin`).
3. **Situs non-Node.js** (`wp-cpanelrust.webmu.dev` / PHP & Static): pastikan `SiteRuntimeControlCard` **tidak** tampil dan halaman detail tetap normal.
4. **Endpoints existing `panel-api`:** `/api/v1/sites/{id}`, `/api/v1/sites/{id}/logs`, `/api/v1/sites/{id}/vhost` tetap `HTTP 200` tanpa perubahan kontrak.

---

## 7. Acceptance Criteria
- [ ] User site `site_*` tetap **non-shell** (`0% diff` pada `sftp_mgr.rs`).
- [ ] `POST /api/v1/sites/{id}/runtime/action` menolak tenant lain (`403`), menolak action di luar enum (`400`), menolak non-Node.js (`400`).
- [ ] `npm install` berjalan tanpa `sh -c`, memakai `--omit=dev --ignore-scripts --no-audit --no-fund`, user `www-data`, timeout `90s`, dan output terpotong `<= 16 KB`.
- [ ] `SiteRuntimeControlCard` memiliki 4 UI states, bebas `alert()`/`confirm()`, rapi di viewport `360×800` & `1440×900` (Light & Dark Mode).
- [ ] `cargo test`, `cargo clippy -- -D warnings`, dan `cd frontend && npm run build` = **0 error / 0 warning**.
- [ ] `[SECURITY-REPORT]` = **PASS** (0 Critical/High).
- [ ] Dokumen `docs/fixes/FIX_20261223_NODEJS_RUNTIME_CONTROL.md` dibuat sebelum laporan selesai.
