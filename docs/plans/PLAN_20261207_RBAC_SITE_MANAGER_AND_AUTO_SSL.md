# PLAN: RBAC Per-Domain (CloudPanel-Style) & Auto-Attach Existing SSL

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK` *(ubah skema DB, tambah role `site_manager`, ubah RBAC & API, > 3 file)*
- **Status:** `DONE`

---

## 1. Background & Root Cause
1. Sidebar (`AppShell.tsx`) dan default route (`App.tsx`) tidak memfilter menu berdasarkan `user.role`, sehingga user non-`system_admin` (`demo` / `tenant_admin`) langsung mendarat di `Dashboard` (`forbidden`) dan melihat menu host (`Firewall & SSH`, `Alerts`, `Audit Log`, `Settings`).
2. Belum ada role **Pengelola Web per Domain (`site_manager`)** ala CloudPanel yang membatasi akses user hanya pada `site_id` tertentu (`user_site_assignments`).
3. Di `crates/proxy-mgr/src/nginx.rs` (`apply_site`), saat site dibuat ulang, `spec.ssl_enabled` bernilai `false` sehingga Nginx hanya membuat `listen 80;`, menyebabkan Cloudflare Error 525 meski sertifikat `/etc/letsencrypt/live/<domain>/fullchain.pem` sudah ada di server.

---

## 2. Desain 4 Role
- `system_admin` (Admin): Full kontrol server & panel (semua menu, default `Dashboard`).
- `tenant_admin` (Tenant Owner / Agency): Semua site, DB, Docker, & Backup di 1 tenant (menu: `Sites`, `Databases`, `Docker`, `Backups`, default `Sites`).
- `site_manager` (Pengelola Web / Per Domain): Terkunci hanya pada domain di `user_site_assignments` (menu: `Sites`, `Databases` terfilter, default `Sites`).
- `tenant_member` (User Read-Only): Read-only pada domain yang di-assign / tenant-nya (menu: `Sites`, `Databases` read-only, default `Sites`).

---

## 3. In-Scope Whitelist
- `docs/plans/PLAN_20261207_RBAC_SITE_MANAGER_AND_AUTO_SSL.md`
- `crates/db/migrations/0010_user_site_assignments.sql`
- `crates/domain/src/rbac.rs`
- `crates/db/src/repo.rs`
- `apps/panel-api/src/admin.rs`
- `apps/panel-api/src/sites.rs`
- `apps/panel-api/src/hosting.rs`
- `apps/panel-api/src/databases.rs`
- `crates/proxy-mgr/src/nginx.rs`
- `frontend/src/api.ts`
- `frontend/src/App.tsx`
- `frontend/src/components/AppShell.tsx`
- `frontend/src/pages/AdminAreaPage.tsx`
- `frontend/src/pages/SitesPage.tsx`
- `frontend/src/pages/DatabasesPage.tsx`

---

## 4. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **RBAC-01** | `@db-architect` | Migrasi `0010_user_site_assignments.sql` & repo queries | `DONE` |
| **RBAC-02** | `@expert-developer` | `Role::SiteManager` di `rbac.rs` + CRUD `assigned_site_ids` di `admin.rs` | `DONE` |
| **RBAC-03** | `@expert-developer` | Enforcement Anti-IDOR per-domain di `sites.rs`, `hosting.rs`, `databases.rs` | `DONE` |
| **RBAC-04** | `@ui-ux-engineer` | Role-aware sidebar, default route, UI assign domain, hide write actions | `DONE` |
| **SSL-01** | `@expert-developer` | Auto-attach existing Let's Encrypt cert di `nginx.rs` (`apply_site`) | `DONE` |
| **RBAC-05** | `@qa-engineer` + `@security-auditor` + `@infra-engineer` | Build, test, deploy VPS, live QA semua role & SSL | `DONE` |
