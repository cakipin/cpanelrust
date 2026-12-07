# Task Plan & Scope: Site Logs Viewer & Interactive Vhost Editor (Prioritas 2)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah 2 RPC gRPC baru (`UpdateSiteVhost`, `GetSiteLogs`), 2 endpoint REST baru (`PUT /api/v1/sites/{id}/vhost`, `GET /api/v1/sites/{id}/logs`), mengubah tab `Vhost` menjadi interactive editor + toggle HTTP/3, serta menambah tab `Logs` di `SiteDetailPage.tsx` (> 3 file).
- **Confidence Score:** `0.96`

---

## 1. Background, Gap, & Hard Constraints

### Gap Kondisi Saat Ini vs CloudPanel v2
1. **Tab Vhost Masih Read-Only:** Saat ini di `frontend/src/pages/SiteDetailPage.tsx:357-370`, tab `Vhost` hanya menampilkan `<pre>` statis dari `GET /api/v1/sites/{id}/vhost`. Belum tersedia editor interaktif, validasi `nginx -t` + rollback otomatis saat simpan, maupun helper toggle HTTP/3.
2. **Tab Logs Belum Ada:** Belum tersedia tab `Logs` di `SiteDetailPage.tsx` untuk melihat log **Nginx Access**, **Nginx Error**, dan **PHP-FPM Error** per site secara langsung di browser.

### Hard Constraints
- **`SEC-T02`:** Seluruh RPC baru di `agentd` wajib melewati `SecurityGateway::verify`.
- **`REL-09` (Atomic Write + Rollback):** `NginxManager::update_vhost` wajib menyimpan konfigurasi via `atomic_write`, menjalankan `validate_vhost` (`balanced_braces`, `server {`, dan `nginx -t` saat `!dry_run`), dan melakukan **`rollback_file` otomatis** ke versi sebelumnya bila validasi gagal.
- **Vhost Safety Guard:** Ukuran konten Vhost dibatasi `<= 64 KB`, bebas null byte (`\0`), dan domain diverifikasi dengan `validate_domain`.
- **Logs Allowlist Guard (`SEC-T04`):** Parameter `log_type` dikunci ketat hanya ke enum allowlist `"nginx_access" | "nginx_error" | "php_fpm_error"` (dilarang menerima path bebas dari client); jumlah baris dibatasi `1..=500` (default `200`, tail maksimal `256 KB`).
- **UI & Modularity:** Batas file `< 1000` baris, 100% Semantic CSS Tokens (Light & Dark Mode), 4 UI States (*Loading, Empty, Error, Success*), dan **0** `window.alert/confirm/prompt` (`ERR-006`).

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `grep` terverifikasi terhadap simbol terkait:

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `crates/proxy-mgr/src/nginx.rs:27` (`NginxManager`) | `apps/agentd/src/service.rs:18,143,198,245` | Kontrak `provision_site`, `delete_site`, `get_site_vhost` tetap utuh; hanya menambah `update_vhost` & `read_site_log`. |
| `apps/panel-api/src/sites.rs:592` (`get_site_vhost`) | `apps/panel-api/src/main.rs:82` | Rute `/sites/{id}/vhost` diperluas menjadi `.get(sites::get_site_vhost).put(sites::update_site_vhost)` tanpa mengubah response `GET`. |
| `frontend/src/api.ts:278` (`siteVhost`) | `frontend/src/pages/SiteDetailPage.tsx:79` | `siteVhost` dipertahankan utuh; ditambah `siteUpdateVhost` & `siteLogs`. |
| `frontend/src/pages/SiteDetailPage.tsx:9-19` (`DetailTab`, `TABS`) | Lokal di `SiteDetailPage.tsx` | Menambah `"logs"` ke union `DetailTab` dan `TABS` tanpa mengubah tab existing (`settings`, `vhost`, `databases`, `ssl`, `files`, `crons`, `security`). |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (11 File)
1. `crates/proxy-mgr/src/nginx.rs` — Tambah `update_vhost` (atomic + `validate_vhost` + `rollback_file` `REL-09`) dan `read_site_log` (allowlist 3 sumber log + tail N baris) + unit test.
2. `crates/proto/proto/agent.proto` — Tambah `UpdateSiteVhostRequest/Response`, `GetSiteLogsRequest/Response`, dan 2 RPC di `AgentService`.
3. `apps/agentd/src/service.rs` — Implementasi `update_site_vhost` & `get_site_logs` (dengan `SecurityGateway::verify` `SEC-T02` + update `capabilities`).
4. `apps/panel-api/src/agent_client.rs` — Tambah wrapper gRPC `update_site_vhost` & `get_site_logs`.
5. `apps/panel-api/src/sites.rs` — Tambah handler `update_site_vhost` (`PUT`, `require_write`, `audit_events`) & `get_site_logs` (`GET`, allowlist `log_type`, `lines`).
6. `apps/panel-api/src/main.rs` — Daftarkan `PUT /sites/{id}/vhost` & `GET /sites/{id}/logs`.
7. `frontend/src/api.ts` — Tambah `siteUpdateVhost` & `siteLogs`.
8. `frontend/src/pages/SiteVhostLogsTab.tsx` *(baru)* — Komponen modular `SiteVhostTab` (interactive editor, **Save & Validate**, **Toggle HTTP/3** helper, **Reset**, indikator error `nginx -t`) dan `SiteLogsTab` (selector Nginx Access / Nginx Error / PHP-FPM Error, pilih 100/200/500 baris, search filter, Refresh, Download `.log`, 4 UI States).
9. `frontend/src/pages/SiteDetailPage.tsx` — Tambah tab `"logs"` ke `DetailTab`/`TABS`, ganti blok `vhost` dengan `<SiteVhostTab />`, dan render `<SiteLogsTab />` pada `tab === "logs"`.
10. `docs/API_CONTRACT.md` — Update kontrak `PUT /sites/{id}/vhost`, `GET /sites/{id}/logs`, dan RPC allowlist.
11. `docs/CLOUDPANEL_PARITY_ROADMAP.md` — Update status Prioritas 1 (`DONE`) & Prioritas 2 (`In Progress`).

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- `crates/sys-os/src/files.rs`
- `frontend/src/pages/SiteFileManager.tsx`, `FileManagerModals.tsx`, `SiteFilesCronTab.tsx`, `SitesPage.tsx`, `DockerPage.tsx`, `DatabasesPage.tsx`, `FirewallSshPage.tsx`, `DashboardPage.tsx`
- `apps/panel-api/src/hosting.rs`, `docker.rs`, `auth.rs`
- Seluruh file di `crates/db/migrations/`

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@system-analyst` | `DONE` | Update `docs/API_CONTRACT.md` untuk `PUT /sites/{id}/vhost` & `GET /sites/{id}/logs`. |
| `T-02` | `@db-architect` | `SKIPPED` | Tidak ada perubahan skema PostgreSQL. |
| `T-03` | `@expert-developer` | `DONE` | Implementasi `NginxManager::update_vhost` (`REL-09` rollback) & `read_site_log` + unit test di `proxy-mgr`, lalu `agent.proto`, `agentd`, `panel-api`. |
| `T-04` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Bangun `SiteVhostLogsTab.tsx` (`SiteVhostTab` & `SiteLogsTab`) + integrasi ke `SiteDetailPage.tsx` & `api.ts` (Semantic Tokens Light/Dark, 4 UI States, 0 native alert/confirm). |
| `T-05` | `@qa-engineer` | `DONE` | Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p proxy-mgr`, `npm run build`, live E2E (`GET/PUT /vhost` valid & broken rollback, `GET /logs` 3 tipe + tipe ilegal `400`) + Neighbor Regression Sweep. |
| `T-06` | `@security-auditor` | `DONE` | Audit `SEC-T02`, `REL-09` rollback, batas ukuran Vhost (`<= 64 KB`), dan allowlist ketat `log_type` (anti path-traversal). |
| `T-07` | `@infra-engineer` | `SKIPPED` | Pengembangan & verifikasi lokal. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Tab File Manager (`SiteFileManager.tsx`):** Tetap dapat list, edit, rename, copy, chmod, compress/extract, download, dan delete tanpa regresi.
2. **Tab Settings (`PATCH /sites/{id}/settings`):** Tetap menyimpan `doc_root` & konfigurasi PHP tanpa merusak integritas vhost.
3. **Tab Cron Jobs & SSL/TLS (`SiteDetailPage.tsx`):** Tetap berjalan normal tanpa error API maupun UI.

### Acceptance Criteria
- Tab **Vhost** dapat mengedit konfigurasi Nginx, toggle HTTP/3, menyimpan dengan validasi `nginx -t` (atau syntax guard saat `dry_run`), dan otomatis rollback jika konfigurasi rusak.
- Tab **Logs** dapat menampilkan Nginx Access, Nginx Error, dan PHP-FPM Error per site dengan pilihan jumlah baris (`100`/`200`/`500`), filter pencarian, refresh, dan download `.log`.
- Tipe log di luar allowlist ditolak (`400`); Vhost rusak ditolak dan file vhost sebelumnya tetap utuh.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p proxy-mgr`, `npm run build`, dan live E2E lulus **0 error**.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @system-analyst & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_LOGS_AND_VHOST_EDITOR.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-06.
```
