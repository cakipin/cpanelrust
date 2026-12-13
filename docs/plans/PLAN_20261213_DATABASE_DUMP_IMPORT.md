# Task Plan & Scope: Real SQL Dump Import (`.sql` / `.sql.gz`, ≤ 50 MB, Zero-OOM Streaming & PG 18.7 Compatibility)

| Field | Nilai |
| :--- | :--- |
| **ID Rencana** | `PLAN_20261213_DATABASE_DUMP_IMPORT` |
| **Tanggal** | `2026-12-13` |
| **Proyek** | CPanelRust (`/Users/cakiphin/projects/CPanelRust`) |
| **Severity** | `P1` (Fitur Inti Database — Export Dump tersedia, tetapi Import Dump Riil gagal pada PG 18.7 & file > 1 MB) |
| **Status** | `APPROVED` |
| **Specialist Estafet** | `@system-analyst` → `@db-architect` → `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |

---

## 1. Akar Masalah (Root Cause)

1. **`pg_dump (PostgreSQL) 18.7` tidak kompatibel dengan `reject_psql_meta_commands`:** `pg_dump` 18.7 menghasilkan `\restrict <key>`, `\unrestrict <key>`, dan `COPY ... FROM stdin;` berakhiran `\.`, sementara `apps/agentd/src/dbprov.rs#L310-L321` memblokir seluruh baris berawalan `\`.
2. **Limit Upload 1 MB Berlapis (`HTTP 413`):** Nginx `/etc/nginx/sites-available/panel.conf` (`client_max_body_size 1m;`) dan `apps/panel-api/src/main.rs#L383` (`RequestBodyLimitLayer::new(1024 * 1024)`) memblokir seluruh upload > 1 MB.
3. **Arsitektur JSON-in-RAM Rawan OOM (VPS 956 MiB RAM):** Membaca file dump ke React `<textarea>` → JSON → gRPC string memakan 3–5× RAM dan tidak mendukung `.sql.gz`.
4. **UI & Modularitas:** `frontend/src/pages/DatabasesPage.tsx` (1,027 baris) melampaui batas modularitas `< 1000` baris dan hanya menyediakan `<input type="file">` mentah tanpa dropzone, progress bar, atau opsi Clean Replace.

---

## 2. Penguncian Scope File (In-Scope vs Out-of-Scope)

### ✅ In-Scope File Whitelist
1. `docs/plans/PLAN_20261213_DATABASE_DUMP_IMPORT.md` *(NEW)*
2. `crates/proto/proto/agent.proto` *(EDIT)*
3. `apps/agentd/Cargo.toml` *(EDIT — `flate2 = "1"`, sudah ada di `Cargo.lock`)*
4. `apps/agentd/src/dbprov.rs` *(EDIT)*
5. `apps/agentd/src/service.rs` *(EDIT)*
6. `apps/panel-api/Cargo.toml` *(EDIT — `tokio` feature `"fs"` + `http-body-util = "0.1"`, sudah ada di `Cargo.lock`)*
7. `apps/panel-api/src/hosting.rs` *(EDIT — visibilitas `pub(crate)` untuk helper DB)*
8. `apps/panel-api/src/agent_client.rs` *(EDIT)*
9. `apps/panel-api/src/db_dump.rs` *(NEW)*
10. `apps/panel-api/src/main.rs` *(EDIT)*
11. `crates/proxy-mgr/src/nginx.rs` *(EDIT)*
12. `frontend/src/api.ts` *(EDIT)*
13. `frontend/src/components/DatabaseDumpTab.tsx` *(NEW)*
14. `frontend/src/pages/DatabasesPage.tsx` *(EDIT — turun < 960 baris)*
15. `docs/fixes/FIX_20261213_DATABASE_DUMP_IMPORT.md` *(NEW)*
16. VPS `/etc/nginx/sites-available/panel.conf` *(scoped location `64m` khusus `/api/v1/databases/[^/]+/import-dump$`)*

### 🚫 Out-of-Scope (Freeze)
- Modul Sites, Backups R2, Docker, Firewall/SSH/AI Audit, Auth/2FA, migrasi DB baru.

---

## 3. Arsitektur Streaming Zero-OOM & Keamanan (Guardrail 11)

- **Endpoint Baru:** `POST /api/v1/databases/{id}/import-dump?clean=false` (endpoint `/import` lama tetap utuh).
- **Streaming Staging:** `panel-api` men-stream HTTP body ke `/var/lib/cpanelrust/tmp-imports/imp-<uuid>.bin` (`0640`) dengan single-flight lock per DB (`409 Conflict`) & hard cap **50 MB**.
- **Gzip Bomb Guard:** `agentd` mendeteksi magic bytes GZIP (`0x1f 0x8b`), men-stream melalui `flate2::read::GzDecoder` dengan hard cap **128 MB** SQL hasil dekompresi + RAII Drop Guard hapus file staging.
- **Stateful `psql` Validator:** Mengizinkan `\.` **hanya** di dalam blok `COPY ... FROM stdin;`, menyaring header PG 17/18 `\restrict <alnum>` & `\unrestrict <alnum>`, dan tetap **memblokir keras** semua meta-command berbahaya (`\!`, `\c`, `\i`, `\ir`, `\o`, `\copy`, `\g`, `\gexec`, `\setenv`, dll.) serta `NUL` byte.
- **Least-Privilege Execution:** `psql` / `mariadb` tetap dijalankan sebagai OS user `nobody` (`uid 65534`) dengan `PGPASSWORD`/`MYSQL_PWD` milik `db_user` tenant.
- **Isolasi Limit:** Hanya route `/api/v1/databases/{id}/import-dump` yang mendapat limit 50 MB (64 MB di Nginx); seluruh route API lain tetap terkunci ketat **1 MB**.

---

## 4. Work Breakdown Structure (WBS)
- **WBS-1:** Dokumen Plan ini.
- **WBS-2:** `agent.proto`, `agentd/Cargo.toml`, `dbprov.rs` (streaming + PG 18 validator + unit tests), `service.rs`.
- **WBS-3:** `panel-api/Cargo.toml`, `hosting.rs`, `agent_client.rs`, `db_dump.rs`, `main.rs`, `crates/proxy-mgr/src/nginx.rs`.
- **WBS-4:** `frontend/src/api.ts`, `DatabaseDumpTab.tsx`, `DatabasesPage.tsx`.
- **WBS-5:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run build`, Security Self-Check 7/7, `cargo zigbuild`.
- **WBS-6:** Deploy ke VPS `139.190.105.108`, update `panel.conf`, uji live round-trip PG 18.7 `.sql`/`.sql.gz` + blokir `\! id`, tulis `FIX_*.md`, commit & push ke `origin/main`.
