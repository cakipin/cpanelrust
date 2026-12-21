# Action Plan: Implementasi Mini-BaaS (Phase 1 MVP)

- **Tanggal:** 2026-12-21
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Fitur baru lintas layer (migrasi DB `0016_mini_baas.sql`, modul backend `panel-api`, endpoint Auto-REST `/baas/v1/*`, serta UI Table Browser & SQL Runner di `frontend`).
- **Confidence Score:** `0.94`

---

## 1. Scope File (In-Scope vs Out-of-Scope)

### In-Scope Whitelist
1. `crates/db/migrations/0016_mini_baas.sql` — Tabel `baas_projects` & `baas_api_keys`.
2. `crates/db/src/baas.rs` & `crates/db/src/lib.rs` — Repository `sqlx` untuk CRUD project, verifikasi API Key, dan metadata tabel.
3. `apps/panel-api/src/baas.rs` & `apps/panel-api/src/main.rs` — Handler manajemen Mini-BaaS (`/api/v1/baas/*`) + Auto-REST Gateway (`/baas/v1/{project_id}/{table}`).
4. `frontend/src/api.ts` — Client API untuk Mini-BaaS.
5. `frontend/src/pages/DatabasesPage.tsx` (atau tab/halaman `BaasPage.tsx`) — UI aktivasi Mini-BaaS, API Key Manager, Table Browser, dan SQL Runner.

### Out-of-Scope Frozen Boundary
- `apps/agentd/*` (tidak perlu diubah).
- `crates/sys-os/*`, `crates/docker-engine/*`, `crates/backup-engine/*`.
- Fitur Realtime WebSocket & Edge Functions (ditunda ke Phase 2).

---

## 2. Matriks Tiket WBS per Subagent

| Urutan | Subagent | Tugas Spesifik | Status |
| :---: | :--- | :--- | :---: |
| **1** | `@system-analyst` | Revisi `docs/PRD_MINI_BAAS.md` (v1.1) & `docs/PROBIS_MINI_BAAS.md`. | `DONE` |
| **2** | `@db-architect` | Rancang `docs/DATABASE_SCHEMA_MINI_BAAS.md` & siapkan migrasi `0016_mini_baas.sql`. | `DONE` *(Desain)* |
| **3** | `@task-planner` | Susun Action Plan & WBS di `docs/plans/PLAN_20261221_MINI_BAAS.md`. | `DONE` |
| **4** | `@expert-developer` | Implementasi `0016_mini_baas.sql`, `crates/db/src/baas.rs`, `apps/panel-api/src/baas.rs`, dan `frontend/src/api.ts`. | `TODO` |
| **5** | `@ui-ux-engineer` | Implementasi UI Table Browser, SQL Runner, & API Key Manager dengan 4 UI States & CSS tokens. | `TODO` |
| **6** | `@qa-engineer` | `cargo check`, `cargo test`, `npm run build`, uji CRUD Auto-REST & Neighbor Regression Sweep. | `TODO` |
| **7** | `@security-auditor` | Audit anti-SQL injection pada SQL Runner & Auto-REST, hashing API Key, dan isolasi tenant. | `TODO` |
| **8** | `@infra-engineer` | Deploy ke Staging + Hard Stop untuk QA User. | `TODO` |

---

## 3. Neighbor Regression Test List
1. **Databases CRUD (`GET/POST/DELETE /api/v1/databases`):** Pembuatan, export/import, dan penghapusan database tetap berjalan normal.
2. **Site & Tenant Isolation:** User tenant A tidak dapat mengakses `baas_projects` milik tenant B.
3. **Auth & Rate Limit:** Endpoint `/api/v1/*` dan `/baas/v1/*` tetap terlindungi tanpa regresi CORS/session.
