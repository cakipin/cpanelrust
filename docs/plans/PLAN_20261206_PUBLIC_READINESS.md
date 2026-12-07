# Action Plan & Scope: Public Readiness Hardening (Linux Staging → Production Gate)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `PARTIAL` — T-01..T-05 selesai & terverifikasi; T-06 (VM Linux + systemd + Nginx + certbot nyata) dan T-07 (`/chrome-devtools` + audit independen) BELUM. Verdict publik tetap NO-GO sampai keduanya lulus.
- **Sumber:** Audit `/system-analyst` + `/infra-engineer` + `/qa-engineer` — verdict `NO-GO` (7 blocker, lihat tabel).

## 1. Blocker yang Ditutup

| Tiket | Blocker | Severity | Agen |
| :-: | :--- | :-: | :--- |
| T-01 | Provisioning DB nyata (MariaDB & PostgreSQL `CREATE DATABASE/USER`, `DROP`, rotasi password) — saat ini hanya baris di `database_resources` | P0 | `@expert-developer` + `@db-architect` |
| T-02 | Rate limit per-IP (login & API) + HSTS + CSP + `Referrer-Policy` + `Permissions-Policy` di `panel-api` | P1 | `@expert-developer` + `@security-auditor` |
| T-03 | Test frontend: Vitest (komponen `PasswordInput`, installer card) + smoke E2E | P1 | `@qa-engineer` |
| T-04 | Paket deploy: `deploy/install.sh` (idempotent), `deploy/nginx/panel.conf` (TLS reverse proxy), env example, backup/restore & rollback runbook | P1 | `@infra-engineer` |
| T-05 | CI: tambah `npm test`, `cargo audit/deny` penuh, job smoke Linux `AGENT_DRY_RUN=false` (container Ubuntu) | P1 | `@infra-engineer` |
| T-06 | **Staging Linux nyata**: VM Ubuntu, `agentd` `DRY_RUN=false`, uji provision site, SSL, WP install + koneksi DB, backup/restore | P0 | `@infra-engineer` + `@qa-engineer` |
| T-07 | QA final: `/chrome-devtools` 360x800 & 1440x900 Light/Dark (0 console/network error), Neighbor Regression Sweep, `[SECURITY-REPORT]` | P1 | `@qa-engineer` + `@security-auditor` |

## 2. Desain Ringkas

- **T-01:** RPC baru `ProvisionDatabase` / `DropDatabase` di `agent.proto`; `agentd` menjalankan perintah via `mysql`/`psql` lewat `Command::arg` (tanpa shell, nama divalidasi `validate_db_name`, password dikirim via stdin/env, tidak pernah di argv/log). `site_installer.rs` & `hosting.rs` memanggil RPC sebelum menulis `wp-config.php`; gagal → rollback baris DB (tanpa orphan secret).
- **T-02:** middleware token-bucket per-IP in-memory (login: 5/mnt, API: 120/mnt) → HTTP `429`. Header dipasang via `SetResponseHeaderLayer` (pola yang sudah ada di `main.rs`). HSTS hanya bila `PANEL_COOKIE_SECURE=true`.
- **T-04:** panel hanya bind `127.0.0.1`, publik lewat Nginx TLS; `agentd` UDS tetap `0600`.
- **T-06:** `HARD STOP` di staging — URL staging diserahkan ke User; **dilarang deploy production** tanpa persetujuan tertulis (Guardrail 1).

## 3. Scope Lock

### In-Scope Whitelist
`crates/proto/proto/agent.proto`, `apps/agentd/src/service.rs`, `apps/agentd/src/dbprov.rs` *(baru)*, `apps/panel-api/src/{agent_client.rs,site_installer.rs,hosting.rs,main.rs,ratelimit.rs(baru)}`, `apps/panel-api/Cargo.toml`, `frontend/package.json`, `frontend/vitest.config.ts` *(baru)*, `frontend/src/**/*.test.tsx` *(baru)*, `deploy/install.sh`, `deploy/nginx/panel.conf`, `deploy/env.example` *(baru)*, `.github/workflows/ci.yml`, `docs/{API_CONTRACT.md,DATABASE_SCHEMA.md,RUNBOOK_DEPLOY.md(baru)}`.

### Out-of-Scope (Frozen)
`migrations/*` (kecuali bila T-01 butuh kolom status, akan diajukan terpisah), `crates/db/*`, `crates/sys-os/src/files.rs`, modul Auth/Password, UI yang sudah lolos QA.

## 4. Blast-Radius & Neighbor Regression
- Callers `create_database` / `delete_database` / `install_site_app` / `create_site(auto_install)`.
- Rate limit tidak boleh memblokir login sah (uji lockout + 429 bersamaan) dan tidak boleh merusak session/CSRF.
- Tab Databases, installer card, export/import SQL harus tetap jalan.
- Zero orphan secrets; `sites.rs` tetap `< 1000` baris (saat ini 993 → T-01 **tidak boleh** menambah baris di sana).

## 5. Acceptance Criteria (Go/No-Go)
1. WordPress di staging Linux terbuka (`/wp-admin/install.php`) dengan DB nyata.
2. `cargo clippy/test`, `npm test/build`, `cargo deny` = 0 error.
3. Rate limit & header terverifikasi via `curl`.
4. `[QA-REPORT]=PASS`, `[SECURITY-REPORT]=PASS`, 0 bug P0/P1.
5. Backup & restore teruji di staging.

## 6. `[HANDOFF]`
Menunggu persetujuan User. Urutan: T-01 → T-02 → T-03 → T-04 → T-05 → T-06 (**HARD STOP staging**) → T-07.
