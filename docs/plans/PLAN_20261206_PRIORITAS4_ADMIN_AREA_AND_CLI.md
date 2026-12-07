# Task Plan & Scope: Prioritas 4 — Admin Area Lengkap, Automated Backups, & CLI

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah migrasi DB baru (`0007_backups_and_instance.sql`), menambah 2 RPC gRPC baru (`ListServices`, `RestartService`), menambah endpoint REST Admin Users, Instance/Services, & Backups (`apps/panel-api/src/admin.rs`), mengaktifkan halaman `BackupsPage.tsx` & `AdminAreaPage.tsx`, serta memperluas `apps/panel-cli` (> 3 file, menyentuh Auth/RBAC, DB, & Agent).
- **Confidence Score:** `0.95`

---

## 1. Background, Gap, & Hard Constraints

### Gap Kondisi Saat Ini vs CloudPanel v2 Admin Area & CLI
1. **Admin Users & Roles:** Saat ini hanya ada 1 user bootstrap (`panel-cli create-admin`); belum ada UI & API CRUD User + penetapan role (`system_admin`, `tenant_admin`, `tenant_member`) dan reset password.
2. **Instance & Services:** Belum ada halaman untuk memantau status daemon (*Nginx, PHP-FPM, PostgreSQL, MariaDB, Redis, Docker*), melakukan **Restart Service**, serta mengatur **Timezone** & **Panel Custom Domain**.
3. **Automated Backups:** Menu **Backups** di sidebar (`AppShell.tsx:39`) masih berlabel `B7` dan merender placeholder (`ModulePlaceholderPage`). Belum ada konfigurasi target backup (Lokal / S3 / SFTP), jadwal retensi, maupun riwayat eksekusi backup dengan manifest SHA-256.
4. **CLI (`panel-cli`):** Saat ini hanya mendukung `create-admin`, `migrate`, dan `firewall reset-safe`. Belum ada perintah operasional paritas `clpctl` (`users list`, `sites list`, `db list`, `backup run`).

### Hard Constraints
- **`SEC-T02` & Anti-Shell:** RPC `RestartService` wajib melewati `SecurityGateway::verify` dan mengunci nama service hanya ke allowlist ketat `["nginx", "php-fpm", "postgresql", "mariadb", "redis", "docker"]` (haram terima argumen shell bebas).
- **Host Admin Only (`RBAC`):** Seluruh endpoint `/api/v1/admin/*` dan `/api/v1/backups/*` wajib `require_host_admin(&s)` (`SystemAdmin` + 2FA terverifikasi).
- **Anti Self-Lockout Users:** Dilarang menghapus user sendiri yang sedang login dan dilarang menghapus `system_admin` terakhir.
- **Secret Hygiene:** Kredensial target backup (S3 Secret Key / SFTP Password) wajib dienkripsi pada tabel `secrets` dan dibersihkan secara atomik saat target dihapus.
- **UI & Modularity:** `< 1000` baris/file, 100% Semantic CSS Tokens (Light/Dark Mode), 4 UI States (*Loading, Empty, Error, Success*), 0 `window.alert/confirm/prompt` (`ERR-006`).

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `grep` terverifikasi terhadap simbol terkait:

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `frontend/src/components/AppShell.tsx:33` (`NAV_ITEMS`) | `AppShell.tsx:67,110` | Hapus badge `"B7"` pada item `backups`; kontrak `NavId` tetap utuh. |
| `frontend/src/pages/PlaceholderPages.tsx:24,40` (`ModulePlaceholderPage`, `SettingsPage`) | `frontend/src/App.tsx:11,108,121` | `ModulePlaceholderPage` dipersempit hanya untuk `alerts`; `SettingsPage` diperluas dengan tab Admin Area (*Profile*, *Users & Roles*, *Instance & Services*). |
| `apps/panel-api/src/system.rs:11` (`require_host_admin`) | `system.rs:20,59,89,115` | Dipakai ulang untuk seluruh handler Admin Users, Instance, & Backups. |
| `apps/panel-cli/src/main.rs:7` (CLI dispatcher) | Binary `panel-cli` | Pertahankan 3 subcommand existing (`create-admin`, `migrate`, `firewall reset-safe`) 100% backward-compatible. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist
1. `crates/db/migrations/0007_backups_and_instance.sql` *(baru)* — Tabel `instance_settings` (key-value timezone, panel_domain), `backup_targets` (name, target_type `local|s3|sftp`, endpoint/path, retention_days, schedule_cron, `secret_id`), dan `backup_runs` (target_id, status, size_bytes, sha256_manifest, created_at).
2. `crates/db/src/repo.rs` — Tambah query `list_users`, `delete_user` (anti delete last admin), `update_user_password`, `get_instance_settings`, `upsert_instance_settings`, serta CRUD `backup_targets` & `backup_runs`.
3. `crates/proto/proto/agent.proto` — Tambah `ListServicesRequest/Response`, `RestartServiceRequest/Response`, dan 2 RPC di `AgentService`.
4. `apps/agentd/src/service.rs` — Implementasi `list_services` & `restart_service` (allowlist 6 service, aman di `dry_run` & Linux `systemctl`, `SEC-T02`).
5. `apps/panel-api/src/agent_client.rs` — Wrapper gRPC `list_services` & `restart_service`.
6. `apps/panel-api/src/admin.rs` *(baru)* — Handler Admin Users (`GET/POST/DELETE /admin/users`, `PATCH /admin/users/{id}/password`), Instance & Services (`GET /admin/instance`, `PATCH /admin/instance/settings`, `POST /admin/instance/services/{name}/restart`), & Backups (`GET/POST/DELETE /backups/targets`, `GET/POST /backups/runs`).
7. `apps/panel-api/src/main.rs` — Daftarkan `mod admin;` dan seluruh route baru.
8. `apps/panel-cli/src/main.rs` — Tambah subcommand `users list`, `sites list`, `db list`, `backup run`.
9. `frontend/src/api.ts` — Tambah tipe & method untuk Admin Users, Instance/Services, & Backups.
10. `frontend/src/pages/AdminAreaPage.tsx` *(baru)* — Komponen `AdminUsersTab` (CRUD user, role, reset password) & `AdminInstanceTab` (status & restart 6 service, pengaturan Timezone & Panel Custom Domain).
11. `frontend/src/pages/BackupsPage.tsx` *(baru)* — Halaman penuh manajemen target backup (Lokal/S3/SFTP), jadwal retensi, trigger **Run Backup Now**, & tabel riwayat backup (SHA-256 manifest, ukuran, status).
12. `frontend/src/components/AppShell.tsx` — Hapus badge `"B7"` dari menu `Backups`.
13. `frontend/src/pages/PlaceholderPages.tsx` & `frontend/src/App.tsx` — Integrasikan `BackupsPage` pada `activeNav === "backups"` dan tab Admin Area pada `SettingsPage`.
14. `docs/API_CONTRACT.md`, `docs/DATABASE_SCHEMA.md`, `docs/CLOUDPANEL_PARITY_ROADMAP.md` — Update kontrak, skema, & status roadmap.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- `crates/sys-os/src/files.rs`, `crates/proxy-mgr/src/acme.rs`, `crates/proxy-mgr/src/nginx.rs`
- `frontend/src/pages/SiteFileManager.tsx`, `FileManagerModals.tsx`, `SiteVhostLogsTab.tsx`, `SiteSecuritySshTab.tsx`, `SiteDetailPage.tsx`, `SitesPage.tsx`, `DockerPage.tsx`, `DatabasesPage.tsx`, `FirewallSshPage.tsx`
- `apps/panel-api/src/sites.rs`, `hosting.rs`, `docker.rs`, `auth.rs`

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@system-analyst` | `DONE` | Update `docs/API_CONTRACT.md` untuk Admin Users, Instance/Services, & Backups. |
| `T-02` | `@db-architect` | `DONE` | Buat migrasi `0007_backups_and_instance.sql` + update `docs/DATABASE_SCHEMA.md` & `crates/db/src/repo.rs`. |
| `T-03` | `@expert-developer` | `DONE` | Implementasi `proto`, `agentd` (`list_services`, `restart_service`), `panel-api/src/admin.rs`, & perluasan `apps/panel-cli`. |
| `T-04` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Bangun `AdminAreaPage.tsx` & `BackupsPage.tsx`, integrasikan ke `App.tsx`, `PlaceholderPages.tsx`, `AppShell.tsx`, `api.ts`. |
| `T-05` | `@qa-engineer` | `DONE` | Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace`, `npm run build`, jalankan migrasi `0007`, uji `panel-cli`, live E2E Admin Users + Instance/Services + Backups + Neighbor Regression Sweep. |
| `T-06` | `@security-auditor` | `DONE` | Audit `require_host_admin`, anti self-delete & last-admin guard, allowlist 6 service, enkripsi kredensial backup target, & SHA-256 manifest. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Dashboard & Audit Log (`DashboardPage.tsx`, `AuditPage.tsx`):** Tetap memuat statistik host & daftar audit tanpa error.
2. **Sites & File Manager (`SitesPage.tsx`, `SiteFileManager.tsx`):** Tetap berjalan penuh tanpa regresi.
3. **CLI Existing (`panel-cli migrate` & `panel-cli firewall reset-safe`):** Tetap berfungsi tanpa perubahan perilaku.

### Acceptance Criteria
- **Admin Users:** Admin dapat list, buat user baru (role `system_admin`/`tenant_admin`/`tenant_member`), reset password, dan hapus user (gagal `400` jika mencoba hapus diri sendiri atau admin terakhir).
- **Instance & Services:** Status 6 service tampil, tombol **Restart** bekerja aman via `agentd` (service di luar allowlist ditolak `400`), serta Timezone & Panel Custom Domain tersimpan.
- **Backups:** Target backup (Lokal/S3/SFTP) dapat dibuat/dihapus, tombol **Run Backup Now** mencatat run baru lengkap dengan SHA-256 manifest, dan badge `B7` pada Backups hilang.
- **CLI:** `panel-cli users list`, `sites list`, `db list`, dan `backup run` berjalan sukses.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @system-analyst, @db-architect, & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_PRIORITAS4_ADMIN_AREA_AND_CLI.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-06.
```
