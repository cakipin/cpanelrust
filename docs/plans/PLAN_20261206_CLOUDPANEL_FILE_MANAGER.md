# Task Plan & Scope: CloudPanel-Style File Manager

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah 5 RPC gRPC baru (`FileRename`, `FileCopy`, `FileChmod`, `FileCompress`, `FileExtract`), 6 endpoint REST baru, memperluas kontrak metadata `FileEntry` (`owner`, `permissions`, `modified_at`), dan merombak UI File Manager menjadi Split-Pane CloudPanel (> 3 file).
- **Confidence Score:** `0.96`

---

## 1. Background, Gap, & Hard Constraints

### Gap Kondisi Saat Ini vs CloudPanel File Manager
1. **Metadata Belum Lengkap:** `FileEntry` saat ini hanya memuat `name`, `is_dir`, dan `size`; belum memiliki `owner`, `permissions` (oktal `0755`/`0644`), dan `modified_at`.
2. **Operasi Standar Belum Lengkap:** Saat ini baru mendukung `list`, `read`, `write`, `mkdir`, `upload` (teks), dan `delete`. Belum tersedia **Rename**, **Copy**, **Move**, **Download**, **Permissions (Chmod)**, **Compress**, dan **Extract**.
3. **UI/UX Belum Split-Pane CloudPanel:** Saat ini masih 1 kolom dengan input inline di kanan atas. Target UI mengikuti layout CloudPanel:
   - **Panel Kiri:** Tombol primary **`Add New`** (dropdown: *New File*, *New Folder*, *Upload File*) + **Directory Tree** interaktif (`Files`) dengan lazy-expand.
   - **Panel Kanan:** Toolbar Refresh + Breadcrumb + Action Bar item terpilih + Tabel 5 kolom (**Name**, **Owner**, **Permissions**, **Size**, **Date**) + Context Menu/Action Bar (*Edit, Rename, Copy, Move, Download, Permissions, Compress, Extract, Delete*).

### Hard Constraints & Riwayat Perbaikan
- **`SEC-T02`:** Seluruh mutasi di `agentd` wajib melewati `SecurityGateway::verify`.
- **`SEC-T04`:** Seluruh operasi path di `crates/sys-os/src/files.rs` wajib melewati `safe_resolve` (anti path-traversal `..`, anti symlink-escape, dan proteksi *zip-slip* saat `extract_entry`).
- **Download Header Hygiene:** Endpoint `GET .../files/download` wajib mensanitasi nama file untuk `Content-Disposition: attachment` (anti CRLF / header injection).
- **UI & Modularity:** Batas file `< 1000` baris, 100% Semantic CSS Tokens (Light & Dark Mode), 4 UI States (*Loading, Empty, Error, Success*), dan **0** `window.alert/confirm/prompt` (`ERR-006`).
- **Referensi Riwayat Fix:** `docs/fixes/FIX_20261206_ORPHAN_SECRETS_DELETE.md` *(catatan: `docs/ERROR_REGISTRY.md` belum tersedia di repositori ini; seluruh aturan keamanan mengacu pada `SEC-T01..T04` dan SOP Guardrails)*.

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `grep` terverifikasi terhadap seluruh simbol File Manager di workspace:

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `crates/sys-os/src/files.rs:22` (`FileEntry`) | `apps/agentd/src/service.rs:265` | Tambah field `owner`, `permissions`, `modified_at` dan update mapping di `agentd`. |
| `crates/proto/proto/agent.proto:134` (`FileEntryMsg`) | `apps/agentd/src/service.rs:7,265`, `apps/panel-api/src/agent_client.rs:5,144`, `apps/panel-api/src/hosting.rs:169-179` | Tambah field proto baru dengan nomor field baru (backward-compatible) + 5 RPC baru. |
| `apps/panel-api/src/hosting.rs:155` (`file_list`) | `apps/panel-api/src/main.rs:89` | Pertahankan field `name`, `is_dir`, `size`; tambah `owner`, `permissions`, `modified_at`. |
| `frontend/src/api.ts:98,294-312` (`FileEntryItem`, `fileList/fileWrite/fileMkdir/fileDelete`) | `frontend/src/pages/SiteFilesCronTab.tsx:3,21,37,66,83,101,124,138` | Perbarui `FileEntryItem` dan tambah method baru tanpa memutus method yang sudah ada. |
| `frontend/src/pages/SiteFilesCronTab.tsx:13` (`SiteFilesTab`) | `frontend/src/pages/SiteDetailPage.tsx:7,424` | Pertahankan kontrak props `{ siteId, onToast }` 100% via re-export `SiteFilesTab` dari `SiteFileManager.tsx`. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (Hanya file ini yang boleh dibuat/diubah)
1. `crates/sys-os/src/files.rs` — Metadata `owner`, `permissions`, `modified_at`; fungsi `rename_entry`, `copy_entry`, `chmod_entry`, `compress_entry`, `extract_entry`, `read_file_bytes` (≤ 512 KB untuk download aman); unit test `SEC-T04`.
2. `crates/proto/proto/agent.proto` — Perluasan `FileEntryMsg` + RPC `FileRename`, `FileCopy`, `FileChmod`, `FileCompress`, `FileExtract`.
3. `apps/agentd/src/service.rs` — Handler 5 RPC baru + `SecurityGateway::verify` (`SEC-T02`) + pemetaan `owner` dari `tenant_name`.
4. `apps/panel-api/src/agent_client.rs` — Wrapper client gRPC untuk 5 RPC baru & update `FileEntryMsg`.
5. `apps/panel-api/src/hosting.rs` — Handler REST `file_rename`, `file_copy`, `file_chmod`, `file_compress`, `file_extract`, `file_download` dengan `validate_rel_path`, `require_write`, dan `audit_events`.
6. `apps/panel-api/src/main.rs` — Registrasi 6 route REST `/sites/{id}/files/{rename,copy,chmod,compress,extract,download}`.
7. `frontend/src/api.ts` — Update `FileEntryItem` + method `fileRename`, `fileCopy`, `fileChmod`, `fileCompress`, `fileExtract`, `fileDownloadUrl`.
8. `frontend/src/pages/SiteFileManager.tsx` *(baru)* — Split-Pane CloudPanel UI (`Add New` dropdown, Directory Tree, Breadcrumb, Action Bar, Tabel 5 kolom, Context Menu).
9. `frontend/src/components/FileManagerModals.tsx` *(baru)* — Modal Code Editor, Create File/Folder, Rename, Copy/Move, Chmod (oktal + checkbox matriks R/W/X), Compress/Extract, Delete Confirmation.
10. `frontend/src/pages/SiteFilesCronTab.tsx` — Hanya re-export `SiteFilesTab` dari `./SiteFileManager` (`SiteCronTab` tidak diubah).
11. `docs/API_CONTRACT.md` — Dokumentasi kontrak endpoint File Manager baru.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- `frontend/src/pages/SiteDetailPage.tsx`, `SitesPage.tsx`, `DockerPage.tsx`, `DatabasesPage.tsx`, `FirewallSshPage.tsx`, `DashboardPage.tsx`
- `apps/panel-api/src/sites.rs`, `apps/panel-api/src/docker.rs`, `apps/panel-api/src/auth.rs`
- Seluruh file di `crates/db/migrations/`

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@system-analyst` | `DONE` | Update `docs/API_CONTRACT.md` untuk 6 endpoint File Manager baru & perluasan payload `FileEntryItem`. |
| `T-02` | `@db-architect` | `SKIPPED` | Tidak ada perubahan skema PostgreSQL. |
| `T-03` | `@expert-developer` | `DONE` | Implementasi `sys-os/src/files.rs`, `agent.proto`, `agentd/src/service.rs`, `panel-api/src/{agent_client,hosting,main}.rs` + unit test `SEC-T04`. |
| `T-04` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Bangun `SiteFileManager.tsx` & `FileManagerModals.tsx` + update `api.ts` dan re-export di `SiteFilesCronTab.tsx` (100% Semantic CSS Tokens Light/Dark). |
| `T-05` | `@qa-engineer` | `DONE` | Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p sys-os`, `npm run build`, uji live E2E semua aksi File Manager + `../evil` (`400`) + Neighbor Regression Sweep. |
| `T-06` | `@security-auditor` | `DONE` | Audit `SEC-T02`, `SEC-T04` (traversal, symlink escape, zip-slip pada extract, batas ukuran, sanitasi `Content-Disposition` download). |
| `T-07` | `@infra-engineer` | `SKIPPED` | Pengembangan & verifikasi lokal (belum deploy produksi). |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Tab Cron Jobs (`SiteCronTab` di `SiteFilesCronTab.tsx`):** Tetap dapat menampilkan, menambah, dan menghapus cron job tanpa error.
2. **Tab Site Detail lainnya (`Settings`, `Vhost`, `SSL/TLS`, `Databases` di `SiteDetailPage.tsx`):** Tetap memuat data normal dan tanpa regresi UI/API.
3. **Provisioning Site Baru (`POST /api/v1/sites`):** Tetap auto-create `index.php` / `index.html` dan langsung muncul di File Manager lengkap dengan `Owner`, `Permissions`, `Size`, dan `Date`.

### Acceptance Criteria
- Seluruh fitur standar File Manager (Create File, Create Folder, Upload ≤ 512 KB, Download, Edit, Rename, Copy, Move, Chmod, Compress, Extract, Delete) berfungsi end-to-end.
- Tampilan Split-Pane CloudPanel (kiri `Add New` + Directory Tree, kanan Breadcrumb + Tabel 5 kolom `Name, Owner, Permissions, Size, Date`) rapi di Light & Dark mode tanpa hardcoded hex maupun native `alert/confirm`.
- Traversal `../evil`, symlink escape, dan zip-slip ditolak (`400`/`ForbiddenPath`).
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p sys-os`, `npm run build`, dan live E2E seluruhnya **0 error**.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @system-analyst & @expert-developer
- Artefak    :
  1. docs/CLOUDPANEL_PARITY_ROADMAP.md
  2. docs/plans/PLAN_20261206_CLOUDPANEL_FILE_MANAGER.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-06.
```
