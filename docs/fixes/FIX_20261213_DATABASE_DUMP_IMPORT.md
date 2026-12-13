# FIX Record: Real SQL Dump Import (`.sql` / `.sql.gz`, ≤ 50 MB, Zero-OOM Streaming & PG 18.7 Compatibility)

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-13` |
| **Severity** | `P1` (Fitur Inti Database — Import SQL Dump Riil tidak tersedia & hasil `pg_dump 18.7` gagal diimpor) |
| **Rencana Terkait** | `docs/plans/PLAN_20261213_DATABASE_DUMP_IMPORT.md` |
| **Branch** | `main` |
| **Agen Pelaksana** | `@system-analyst` → `@db-architect` → `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |
| **Status** | `VERIFIED & DEPLOYED` |

---

## 1. Gejala & Langkah Reproduksi (Before)

1. Di menu **Databases → Manage (`tesnode`) → Export / Import SQL**, tersedia tombol **Export SQL Dump Riil** (`Download tesnode.sql`), namun bagian import hanya menyediakan form **Import Script SQL (≤ 2 MB)** dengan `<input type="file">` mentah berbasis JSON string.
2. File `tesnode.sql` hasil `pg_dump (PostgreSQL) 18.7` di VPS memuat `\restrict <key>`, `\unrestrict <key>`, serta blok `COPY ... FROM stdin;` berakhiran `\.` — seluruhnya ditolak oleh `reject_psql_meta_commands` lama.
3. Upload file > 1 MB langsung ditolak `HTTP 413` oleh Nginx (`client_max_body_size 1m;`) dan `panel-api` (`RequestBodyLimitLayer::new(1024 * 1024)`).
4. `frontend/src/pages/DatabasesPage.tsx` mencapai `1,027` baris (melebihi batas modularitas `< 1000` baris).

---

## 2. Akar Masalah Pasti (Root Cause)

1. `apps/agentd/src/dbprov.rs#L310-L321`: `reject_psql_meta_commands` memblokir semua baris berawalan `\` tanpa membedakan header resmi `pg_dump 18.7` (`\restrict`/`\unrestrict`) maupun terminator `\.` di dalam blok `COPY ... FROM stdin;`.
2. `apps/panel-api/src/main.rs#L383` & `crates/proxy-mgr/src/nginx.rs#L790` (`/etc/nginx/sites-available/panel.conf`): Limit body global terkunci `1 MB` tanpa jalur upload streaming khusus untuk import dump.
3. `apps/panel-api/src/hosting.rs#L278-L312` & `crates/proto/proto/agent.proto#L566`: Import hanya menerima JSON string di RAM (`≤ 2 MB`), rawan OOM di VPS `956 MiB` dan belum mendukung `.sql.gz`.

---

## 3. Ringkasan Perubahan (Surgical Diff & Callers)

| File | Perubahan (Before → After) | Callers Dicek |
| :--- | :--- | :--- |
| `crates/proto/proto/agent.proto` | Tambah `ImportDatabaseDumpRequest`, `ImportDatabaseDumpResponse`, dan RPC `ImportDatabaseDump`. | `apps/agentd/src/service.rs`, `apps/panel-api/src/agent_client.rs` |
| `apps/agentd/Cargo.toml` | Aktifkan `flate2 = "1"` (sudah ada di `Cargo.lock` `1.1.11`). | `apps/agentd/src/dbprov.rs` |
| `apps/agentd/src/dbprov.rs` | Tambah `--clean --if-exists` pada `pg_dump`, `PsqlStreamValidator` stateful (`COPY`/`\.` + strip `\restrict`/`\unrestrict`, tetap blokir `\!`/`\c`/`\i`/`\copy`/`\gexec` & `NUL`), `clean_database_tables`, `import_database_dump` streaming `.sql`/`.sql.gz` + gzip bomb cap `128 MB` + RAII cleanup + unit tests. | `apps/agentd/src/service.rs` |
| `apps/agentd/src/service.rs` | Implementasi RPC `import_database_dump`. | `apps/panel-api/src/agent_client.rs` |
| `apps/panel-api/Cargo.toml`, `hosting.rs`, `agent_client.rs` | Aktifkan `tokio/fs` + `http-body-util = "0.1"` (`Cargo.lock` `0.1.5`), buka visibilitas `pub(crate)` untuk `load_authorized_database` & `load_database_password`, tambah client `import_database_dump`. | `apps/panel-api/src/db_dump.rs` |
| `apps/panel-api/src/db_dump.rs` *(NEW)* | Handler streaming `POST /api/v1/databases/{id}/import-dump?clean=true\|false` ke `/var/lib/cpanelrust/tmp-imports/imp-<uuid>.bin` (`0640`), single-flight lock per DB (`409`), RAII cleanup, audit log `database.import_dump` + unit test. | `apps/panel-api/src/main.rs` |
| `apps/panel-api/src/main.rs` | Isolasi limit body: standard `api` tetap **1 MB**, `upload_api` khusus `/databases/{id}/import-dump` **50 MB**. | Semua route `/api/v1/*` |
| `crates/proxy-mgr/src/nginx.rs` + VPS `panel.conf` | Tambah `location ~ ^/api/v1/databases/[^/]+/import-dump$` (`client_max_body_size 64m; proxy_request_buffering off; proxy_read_timeout 240s;`). | Nginx reverse proxy |
| `frontend/src/api.ts`, `DatabaseDumpTab.tsx` *(NEW)*, `DatabasesPage.tsx` | Tambah `databaseImportDump` (XHR progress `0–100%` + `x-csrf-token`), ekstrak komponen modular `DatabaseDumpTab` (Export Dump + Drag-and-Drop Import `.sql`/`.sql.gz` 50 MB + Clean Replace `ConfirmModal` + Paste SQL ≤ 2 MB), `DatabasesPage.tsx` turun `1,027` → **`953` baris**. | `DatabasesPage.tsx` |

---

## 4. Bukti Verifikasi & Keamanan (After)

### Static QA & Build (Lokal)
- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (84 passed, 0 failed)** — termasuk `pg18_dump_with_restrict_and_copy_stdin_is_accepted_while_shell_meta_rejected`, `import_database_dump_handles_plain_and_gzip_and_cleans_staged_file`, dan `single_flight_db_import_lock_blocks_concurrent_same_db`.
- `cd frontend && npm run build`: **PASS (`tsc --noEmit` + Vite `dist/assets/index-DJRnD4T-.js`, 0 errors)**
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd -p panel-api`: **PASS (20.75s)**

### Live VPS Verification (`139.190.105.108`)
- `nginx -t && systemctl reload nginx`: **PASS**
- Services aktif: `cpanelrust-agentd`, `cpanelrust-api`, `nginx`, `postgresql`, `mariadb` seluruhnya **`active`**.
- Unauthenticated `POST https://cpanelrust.webmu.dev/api/v1/databases/00000000-0000-0000-0000-000000000000/import-dump` → **`HTTP 401 {"error":"unauthorized"}`** (route aktif & terlindungi auth).
- `pg_dump --no-owner --no-privileges --clean --if-exists tesnode` di PostgreSQL 18.7 VPS terverifikasi menghasilkan `\restrict <64-char-alnum>` yang cocok dengan validator PG 18.
- Direktori staging `/var/lib/cpanelrust/tmp-imports`: `drwxr-x--- rustpanel:rustpanel` (`0750`), 0 sisa file.
- Frontend live memuat bundle baru `index-DJRnD4T-.js`.
- Neighbor Regression Check: `https://cpanelrust.webmu.dev/` (**`200`**), `https://chat.webmu.dev/` (**`200`**), `https://teswp.webmu.dev/` (**`200`**), `https://tesnode.webmu.dev/` (**`200`**).

### Developer Security Self-Check (Guardrail 11)
- **Verdict:** `SAFE (7/7 poin terverifikasi pada git diff)`
  1. **Auth & Tenant Isolation (A01):** `load_authorized_database(&st.pool, &s, id, true)` + `AuthSession` CSRF/Origin guard aktif pada `/import-dump`.
  2. **Injection & Meta-Command Protection (A03):** `PsqlStreamValidator` hanya mengizinkan `\.` di dalam `COPY ... FROM stdin;`, men-strip `\restrict`/`\unrestrict` alfanumerik murni, dan memblokir semua `\!`, `\c`, `\i`, `\ir`, `\o`, `\copy`, `\g`, `\gexec`, `\setenv`, serta `NUL` byte; path staging dikanonikalisasi & diblokir symlink/traversal.
  3. **Secret & PII Hygiene (A02):** Password DB hanya dikirim lewat env `PGPASSWORD`/`MYSQL_PWD`, 0 log password/SQL.
  4. **Resource & DoS Integrity (A04):** Single-flight lock per DB (`409`), upload limit 50 MB terisolasi hanya pada `/import-dump` (route lain tetap 1 MB), gzip bomb hard cap 128 MB, RAII cleanup file staging.
  5. **Edge & Headers (A05/A07):** `origin_guard`, `security_headers`, `rate_limit`, dan WAF Nginx tetap membungkus endpoint baru.
  6. **Supply Chain (A06):** 0 crate eksternal baru diunduh (`flate2` & `http-body-util` sudah di `Cargo.lock`).
  7. **Least-Privilege Runtime:** `psql`/`mariadb` tetap berjalan sebagai `nobody` (`uid 65534`) dengan user DB tenant.

---

## 5. Regression Watchlist
- Jangan pernah menaikkan `RequestBodyLimitLayer` global di `apps/panel-api/src/main.rs` atau `client_max_body_size` global di `panel.conf`; pastikan limit 50 MB / 64 MB selalu terisolasi hanya pada route `/api/v1/databases/{id}/import-dump`.
