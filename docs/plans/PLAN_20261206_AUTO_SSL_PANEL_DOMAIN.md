# Action Plan & Scope: Auto-Configure Nginx & Auto-SSL Panel Custom Domain

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (**HARD STOP di Staging — Guardrail 1**)
- **Kebijakan Lock:** Fitur **WordPress** (`teswp.webmu.dev`, installer WP) tetap **100% FROZEN**.

---

## 1. Latar Belakang & Akar Masalah
Menu **Panel Custom Domain** di **Settings ➔ Instance & Panel Settings** sebelumnya hanya menyimpan nilai ke database (`instance_settings.panel_domain`), belum otomatis memperbarui `/etc/nginx/sites-available/panel.conf`, menerbitkan sertifikat Let's Encrypt, maupun menambahkan origin `https://<domain>` ke `origin_guard`. Akibatnya domain panel baru gagal TLS handshake (`Cloudflare 525`).

## 2. Blast-Radius & Caller Impact Matrix
| Simbol / File | Pemanggil (*Callers*) | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `POST /api/v1/admin/instance` (`apps/panel-api/src/admin.rs`) | `frontend/src/api.ts`, `AdminAreaPage.tsx` | Tetap menerima `{ timezone, panel_domain }`; response diperluas backward-compatible `{ ok, ssl_issued, panel_url, message }`. |
| `origin_guard` (`apps/panel-api/src/session.rs`) | Seluruh route mutasi `/api/v1/*` | Tetap mengizinkan `PANEL_ALLOWED_ORIGINS` + `https://<panel_domain>` dinamis dari `AppState`. |
| `/etc/nginx/sites-available/panel.conf` | Nginx host | Backup in-memory + rollback otomatis bila `certbot` atau `nginx -t` gagal. |

## 3. Scope Lock
- **In-Scope Whitelist (8 File):**
  1. `crates/proto/proto/agent.proto`
  2. `crates/proxy-mgr/src/nginx.rs`
  3. `apps/agentd/src/main.rs`
  4. `apps/panel-api/src/agent_client.rs`
  5. `apps/panel-api/src/state.rs`, `apps/panel-api/src/main.rs`, `apps/panel-api/src/session.rs`
  6. `apps/panel-api/src/admin.rs`
  7. `frontend/src/api.ts`, `frontend/src/pages/AdminAreaPage.tsx`
  8. `docs/plans/PLAN_20261206_AUTO_SSL_PANEL_DOMAIN.md`
- **Out-of-Scope (FROZEN):** Seluruh fitur WordPress (`installer.rs` WP logic, `site_installer.rs`, `teswp.webmu.dev`), `migrations/*`, `crates/db/*`, `apps/panel-api/src/sites.rs`, `tesnode.webmu.dev`.

## 4. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **PD-01** | `@expert-developer` | Tambah RPC `ConfigurePanelDomain` di `agent.proto`, implementasi `configure_panel_domain` (+ rollback) di `nginx.rs` & `agentd`. | `DONE` |
| **PD-02** | `@expert-developer` | Wire `agent_client::configure_panel_domain`, `dynamic_panel_origin` di `state.rs`/`main.rs`/`session.rs`, dan `admin.rs`. | `DONE` |
| **PD-03** | `@ui-ux-engineer` | Update `api.ts` & `AdminAreaPage.tsx` (loading state SSL + banner URL HTTPS sukses). | `DONE` |
| **PD-04** | `@security-auditor` | Build, unit test, & 7-poin Security Self-Check pada `git diff`. | `DONE` |
| **PD-05** | `@infra-engineer` + `@qa-engineer` | Build/deploy staging `139.190.105.108` & Live QA `staging-cpanelrust.webmu.dev` (**HARD STOP di Staging**). | `DONE` |

## 5. Neighbor Regression Test List
1. `https://teswp.webmu.dev/` (**WordPress FROZEN**) tetap `HTTP 200`.
2. `https://tesnode.webmu.dev/` (**Node.js**) tetap `HTTP 200` JSON.
3. Login, CSRF (`origin_guard`), dan seluruh tab Dashboard di `https://staging-cpanelrust.webmu.dev/` bebas error `403`/`500`/`525`.
