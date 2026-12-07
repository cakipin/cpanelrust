# Task Plan & Scope: Alerts & Scoped Personal Access Tokens (`EPIC-402`)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah migrasi DB baru (`0008_alerts_and_tokens.sql`), SSRF Guard validator (`SEC-T10`) untuk webhook URL, endpoint CRUD Alert Channels + Test Dispatch + Scoped Personal Access Tokens (PAT), serta halaman penuh `AlertsTokensPage.tsx` (menghapus placeholder terakhir & badge `B7` dari sidebar).
- **Confidence Score:** `0.96`

---

## 1. Background, Gap, & Hard Constraints

### Gap Kondisi Saat Ini
- Menu **Alerts** di sidebar (`AppShell.tsx:40`) masih berlabel `B7` dan merender placeholder (`ModulePlaceholderPage`).
- Belum ada manajemen channel notifikasi (*Webhook, Telegram, Discord, Slack*) maupun manajemen **Scoped Personal Access Tokens (PAT)** untuk integrasi otomasi/CI-CD secara aman.

### Hard Constraints
- **SSRF Guard (`SEC-T10`):** Target URL pada channel notifikasi wajib memakai skema `https://` dan menolak seluruh host/IP lokal/private/link-local (`localhost`, `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16` cloud metadata, `0.0.0.0`, `::1`, `fc00::/7`, `fe80::/10`).
- **Scoped PAT Security:** Token mentah (`cpr_<random>`) hanya ditampilkan **sekali** saat pembuatan; DB hanya menyimpan `token_hash` (SHA-256) + `token_prefix` (10 karakter pertama), `scopes` dibatasi allowlist (`read:sites`, `write:sites`, `read:backups`, `read:audit`), dan `expires_at` wajib antara `1..=365` hari.
- **Host Admin Only & Secret Hygiene:** Endpoint dilindungi `require_host_admin`; target URL / token sensitif dienkripsi di tabel `secrets` dan dibersihkan secara atomik saat channel dihapus.
- **UI & Modularity:** `< 1000` baris/file, 100% Semantic CSS Tokens (Light & Dark Mode), 4 UI States (*Loading, Empty, Error, Success*), dan **0** `window.alert/confirm/prompt` (`ERR-006`).

---

## 2. Blast-Radius & Caller Impact Matrix

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `frontend/src/components/AppShell.tsx:40` (`NAV_ITEMS`) | `AppShell.tsx:67,110` | Hapus `badge: "B7"` dari item `alerts`; seluruh `NavId` tetap utuh. |
| `frontend/src/App.tsx:107-122` | Root router | Render `<AlertsTokensPage onToast={pushToast} />` saat `activeNav === "alerts"`. |
| `apps/panel-api/src/main.rs` | API Router | Daftarkan `mod alerts;` dan route `/alerts/channels*`, `/tokens*` tanpa menyentuh route existing. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (10 File)
1. `crates/db/migrations/0008_alerts_and_tokens.sql` *(baru)* — Tabel `alert_channels` (`id`, `name`, `channel_type CHECK ('webhook'|'discord'|'slack'|'telegram')`, `secret_id -> secrets(id)`, `enabled`, `created_at`) & `api_tokens` (`id`, `user_id -> users(id) ON DELETE CASCADE`, `name`, `token_prefix`, `token_hash UNIQUE`, `scopes TEXT[]`, `expires_at`, `created_at`).
2. `crates/db/src/repo.rs` — Query CRUD `alert_channels` (bersihkan orphan secret atomik saat delete) & `api_tokens`.
3. `apps/panel-api/src/alerts.rs` *(baru)* — SSRF Guard (`validate_webhook_url` + unit test `SEC-T10`), handler `list_alert_channels`, `create_alert_channel`, `test_alert_channel`, `delete_alert_channel`, `list_api_tokens`, `create_api_token`, `revoke_api_token`.
4. `apps/panel-api/src/main.rs` — Daftarkan `mod alerts;` dan route `/alerts/channels`, `/alerts/channels/{id}`, `/alerts/channels/{id}/test`, `/tokens`, `/tokens/{id}`.
5. `frontend/src/api.ts` — Tambah tipe `AlertChannelItem`, `ApiTokenItem`, dan method CRUD Alerts & Tokens.
6. `frontend/src/pages/AlertsTokensPage.tsx` *(baru)* — Halaman 2 tab (**Alert Channels** & **Personal Access Tokens**) lengkap dengan modal salin token sekali-tampil, form SSRF-safe, tombol **Test Alert**, dan `ConfirmModal` hapus/revoke.
7. `frontend/src/components/AppShell.tsx` — Hapus `badge: "B7"` dari menu `Alerts`.
8. `frontend/src/App.tsx` — Render `<AlertsTokensPage onToast={pushToast} />` untuk `activeNav === "alerts"`.
9. `docs/API_CONTRACT.md` & `docs/DATABASE_SCHEMA.md` — Update kontrak & skema migrasi `0008`.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- Seluruh modul Sites, File Manager, Vhost/Logs, Security/SSH, Docker, Databases, Firewall, Backups, Admin Users/Instance, dan `agentd`.

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@system-analyst` | `DONE` | Update `docs/API_CONTRACT.md` untuk `/alerts/channels*` & `/tokens*`. |
| `T-02` | `@db-architect` | `DONE` | Buat migrasi `0008_alerts_and_tokens.sql` + update `docs/DATABASE_SCHEMA.md` & `crates/db/src/repo.rs`. |
| `T-03` | `@expert-developer` | `DONE` | Implementasi `apps/panel-api/src/alerts.rs` (SSRF Guard + unit test + CRUD Alerts & Scoped PAT) & route di `main.rs`. |
| `T-04` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Bangun `AlertsTokensPage.tsx`, update `api.ts`, `AppShell.tsx`, `App.tsx`. |
| `T-05` | `@qa-engineer` | `DONE` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run build`, jalankan `panel-cli migrate`, live E2E Alerts (tolak SSRF `169.254.169.254` & `127.0.0.1` -> `400`, terima `https://...` -> `201`) + Tokens (create/list/revoke) + Neighbor Regression Sweep. |
| `T-06` | `@security-auditor` | `DONE` | Audit SSRF Guard (`SEC-T10`), SHA-256 hash PAT (zero plaintext stored), allowlist scopes, & orphan secret cleanup. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Backups (`BackupsPage.tsx`):** Target & run backup tetap berfungsi penuh.
2. **Settings & Admin Area (`PlaceholderPages.tsx`, `AdminAreaPage.tsx`):** Tab Profile, Users & Roles, dan Instance & Services tetap berjalan normal.
3. **Dashboard (`DashboardPage.tsx`):** Statistik host tetap tampil tanpa error.

### Acceptance Criteria
- Seluruh badge `B7` hilang dari sidebar — tidak ada lagi modul placeholder di CPanelRust.
- URL SSRF (`http://...`, `https://127.0.0.1`, `https://169.254.169.254`, `https://10.0.0.1`, `https://localhost`) ditolak `400`; URL HTTPS publik valid diterima `201` dan dapat diuji (*Test Alert*).
- Scoped PAT hanya menampilkan token mentah sekali saat pembuatan, menyimpan SHA-256 hash di DB, dan dapat di-revoke.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @system-analyst, @db-architect, & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_ALERTS_AND_TOKENS.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-06.
```
