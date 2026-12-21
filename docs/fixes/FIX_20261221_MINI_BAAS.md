# FIX / Feature Record: Mini-BaaS CPanelRust (Phase 1 MVP)

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-21` |
| **Jalur** | `FULL TRACK` |
| **Referensi Plan** | `docs/plans/SCOPE_PLAN_20261221_MINI_BAAS.md`, `docs/plans/PLAN_20261221_MINI_BAAS.md` |
| **Agen Pelaksana** | `@expert-developer` → `@qa-engineer` |
| **Status** | `QA PASS — HARD STOP (MENUNGGU PERSETUJUAN DEPLOY STAGING/PROD)` |

---

## 1. Ringkasan Perubahan (`[SCOPE-GATE-CHECK]` — 100% Whitelist)

| File | Baris | Perubahan |
| :--- | :---: | :--- |
| `crates/db/migrations/0016_mini_baas.sql` *(NEW)* | 25 | Tabel `baas_projects` (`database_id UNIQUE REFERENCES database_resources(id) ON DELETE CASCADE`, `max_rows_per_request BETWEEN 1 AND 1000`) & `baas_api_keys` (`key_hash` SHA-256 + partial index `WHERE revoked_at IS NULL`). |
| `crates/db/src/baas.rs` *(NEW)* | 259 | Repository `sqlx` untuk CRUD project, list/create/revoke API key, dan `verify_api_key` (join project + `database_resources`). |
| `crates/db/src/lib.rs` | — | Export `pub mod baas;`. |
| `apps/panel-api/src/baas.rs` *(NEW)* | 714 | Endpoint manajemen `/api/v1/baas/*` + Auto-REST Gateway `/baas/v1/{project_id}/{table}` (`GET`/`POST`/`PATCH`/`DELETE`/`OPTIONS`), RBAC `anon` (Read-Only) vs `service_role` (Full CRUD), anti-SQL-injection ketat, anti-unfiltered `PATCH`/`DELETE`, CORS per `allowed_origins`, dan 3 unit test. |
| `apps/panel-api/src/main.rs` | — | Daftarkan `mod baas;`, route `/api/v1/baas/*` (di balik `origin_guard` + `AuthSession`), dan `/baas/v1/{project_id}/{table}` (dengan `rate_limit`, `security_headers`, `1 MB` body limit). |
| `frontend/src/api.ts` | — | Tipe `BaasProject`, `BaasApiKey`, dan client methods `baasGetByDatabase`, `baasEnable`, `baasUpdateProject`, `baasDisableProject`, `baasCreateKey`, `baasRevokeKey`. |
| `frontend/src/components/DatabaseBaasTab.tsx` *(NEW)* | 475 | UI modular Mini-BaaS: 4 UI States (Loading/Empty/Error/Success), 100% Semantic CSS Tokens, 0 `window.alert`/`confirm` (`ConfirmModal`), One-Time Secret Reveal, API Key Manager, dan contoh `curl`. |
| `frontend/src/pages/DatabasesPage.tsx` | 959 | Tambah tab `Mini-BaaS API` (`<DatabaseBaasTab />`), tetap `< 1000` baris. |

---

## 2. Bukti Verifikasi & Keamanan

### Static QA & Unit Tests
- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (89 passed, 0 failed)** — termasuk:
  - `baas::tests::validates_pg_identifiers_and_blocks_sql_injection`
  - `baas::tests::builds_safe_select_and_blocks_unfiltered_delete_or_patch`
  - `baas::tests::generates_prefixed_hashed_baas_keys`
- `cd frontend && npm run build`: **PASS (`tsc --noEmit` + Vite `index-CM7K-aOs.js`, 0 errors)**
- Modularitas `< 1000` baris: seluruh file baru & termodifikasi `< 1000` baris (`DatabasesPage.tsx` = `959`, `baas.rs` = `714`, `DatabaseBaasTab.tsx` = `475`, `db/baas.rs` = `259`).
- Out-of-Scope Freeze: `apps/agentd/*`, `crates/sys-os/*`, `crates/docker-engine/*`, `crates/backup-engine/*`, dan migrasi `0001..0015` **0 perubahan**.

### Developer Security Self-Check (Guardrail 11)
- **Verdict:** `SAFE (7/7 poin terverifikasi pada git diff)`
  1. **Auth & Tenant Isolation (A01):** Manajemen `/api/v1/baas/*` memakai `hosting::load_authorized_database` (tenant write isolation); Auto-REST `/baas/v1/*` memverifikasi SHA-256 `key_hash` + `revoked_at IS NULL` + `status = 'active'` dan mengunci `anon` menjadi Read-Only (`GET` only).
  2. **Injection & Mass-Mutation Guard (A03):** Identifier tabel/kolom wajib lolos `is_valid_pg_ident` (`[A-Za-z_][A-Za-z0-9_]{0,62}`), literal di-escape ketat (`quote_pg_str`/`quote_pg_literal`, tolak `\0`), `PATCH`/`DELETE` tanpa filter ditolak (`400`), `limit` di-clamp `1..=max_rows_per_request` (`<= 1000`).
  3. **Secret Hygiene (A02):** API Key hanya disimpan sebagai hash SHA-256; plaintext hanya ditampilkan 1 kali saat pembuatan.
  4. **State & Cascade Integrity (A04):** `ON DELETE CASCADE` dari `database_resources(id)` & `tenants(id)` mencegah orphan record.
  5. **Edge, CORS & Rate Limit (A05/A07):** `/baas/v1/*` tetap dibungkus `rate_limit`, `security_headers`, `1 MB` body limit, dan CORS sesuai `allowed_origins` project.
  6. **Supply Chain (A06):** 0 dependensi baru.
  7. **Least-Privilege Execution:** Query Auto-REST dieksekusi melalui `agent_client::query_database` yang berjalan sebagai OS user `nobody` + `db_user` tenant.
