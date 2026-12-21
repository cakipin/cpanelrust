# Task Scope Plan: Mini-BaaS CPanelRust

- **Tanggal:** 2026-12-21
- **Jalur:** `FULL TRACK`
- **Referensi:** `docs/PRD_MINI_BAAS.md` (v1.1), `docs/PROBIS_MINI_BAAS.md`, `docs/DATABASE_SCHEMA_MINI_BAAS.md`, `docs/plans/PLAN_20261221_MINI_BAAS.md`

---

## 1. SOP Scope Enforcer (`/sop-scope-enforcer`)
- **Batas Ukuran File:** Setiap file baru/termodifikasi wajib **< 1000 baris** (modular).
- **UI/UX:** Wajib menggunakan *semantic CSS variables* (0 hardcoded hex), 4 UI States (*Loading, Empty, Error, Success*), dan 0 `window.alert`/`confirm` native.
- **Keamanan:** Wajib lulus 7-Poin Security Self-Check & `[SECURITY-REPORT]` sebelum Staging.

### In-Scope Whitelist (Hanya File Ini yang Boleh Disentuh)
1. `crates/db/migrations/0016_mini_baas.sql` *(baru)*
2. `crates/db/src/baas.rs` *(baru)*
3. `crates/db/src/lib.rs` *(export modul `baas`)*
4. `apps/panel-api/src/baas.rs` *(baru)*
5. `apps/panel-api/src/main.rs` *(registrasi route `/api/v1/baas/*` & `/baas/v1/*`)*
6. `frontend/src/api.ts` *(client API Mini-BaaS)*
7. `frontend/src/pages/DatabasesPage.tsx` *(atau `BaasPage.tsx` untuk UI Table Browser, SQL Runner, & API Key Manager)*

### Out-of-Scope Frozen Boundary (Dilarang Disentuh)
- `apps/agentd/*`, `crates/sys-os/*`, `crates/docker-engine/*`, `crates/backup-engine/*`
- `crates/db/migrations/0001..0015` (migrasi lama terkunci)
- Halaman lain (`SitesPage`, `DockerPage`, `FirewallSshPage`, `BackupsPage`, `AuditPage`, `AdminAreaPage`)

---

## 2. DB Architect Gate (`/db-architect`)
- **Migrasi:** `0016_mini_baas.sql` (additive-only, *zero-downtime*).
- **Integritas:** `baas_projects.database_id` `UNIQUE REFERENCES databases(id) ON DELETE CASCADE`; `baas_api_keys.project_id` `REFERENCES baas_projects(id) ON DELETE CASCADE`.
- **Keamanan Data:** `key_hash` (SHA-256) + partial index `WHERE revoked_at IS NULL`.
- **Anti-Load-Spike:** `max_rows_per_request` dibatasi `1..=1000` (default `100`).

---

## 3. Infra Engineer Gate (`/infra-engineer`)
- **Pre-Deploy Gate:** `cargo check --workspace`, `cargo test`, dan `npm run build` (`tsc --noEmit && vite build`) wajib **0 error**.
- **Staging-First & Hard Stop:** Deploy hanya ke lingkungan **Staging** terlebih dahulu, verifikasi migrasi `0016_mini_baas.sql` sukses, lalu **HARD STOP** untuk QA User sebelum menyentuh Production.

---

## 4. Status Persetujuan (`/task-planner`)
- **Status:** `MENUNGGU PERSETUJUAN USER` (Guardrail 2 — belum ada kode aplikasi yang ditulis).
