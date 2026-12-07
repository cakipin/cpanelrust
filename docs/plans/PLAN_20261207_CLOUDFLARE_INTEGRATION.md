# PLAN: Integrasi CPanelRust × Cloudflare (WAF Edge Sync, R2 Preset, Auto DNS)

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK` *(skema DB baru `0012_cloudflare_integration.sql`, enkripsi AES-256-GCM pada `secrets`, klien HTTP Cloudflare API v4, 5 endpoint API baru, integrasi di 3 halaman UI)*
- **Status:** `DONE`

---

## 1. Kontrol Keamanan Mutlak (Proteksi API Token & Zone ID)
1. **Envelope Encryption (AES-256-GCM) at Rest:** Cloudflare API Token tidak pernah disimpan plaintext — dienkripsi via `db::crypto::seal(&st.key, ..., "cloudflare_api_token", Some("cloudflare"))` ke tabel `secrets`.
2. **Zero Exposure & Masking:** `GET /api/v1/cloudflare/config` tidak pernah mengembalikan plaintext token maupun full raw `zone_id` (hanya `has_token: bool` dan `zone_id_masked: "a1b2••••90ef"`).
3. **Strict Input Validation & Anti-SSRF:** `zone_id` divalidasi mutlak 32 karakter hex (`^[a-f0-9]{32}$`), dan seluruh request dikunci ke `https://api.cloudflare.com/client/v4/...`.
4. **Strict RBAC (`SystemAdmin` + 2FA):** Semua endpoint `/api/v1/cloudflare/*` mewajibkan `require_admin(&s)?`.

## 2. In-Scope Whitelist
- `docs/plans/PLAN_20261207_CLOUDFLARE_INTEGRATION.md`
- `crates/db/migrations/0012_cloudflare_integration.sql`
- `crates/db/src/security.rs`
- `apps/panel-api/src/cloudflare.rs`, `apps/panel-api/src/security_suite.rs`, `apps/panel-api/src/sites.rs`, `apps/panel-api/src/main.rs`
- `frontend/src/api.ts`, `frontend/src/pages/SecuritySuiteTabs.tsx`, `frontend/src/pages/FirewallSshPage.tsx`, `frontend/src/pages/BackupsPage.tsx`, `frontend/src/pages/SitesPage.tsx`

## 3. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **CF-01** | `@db-architect` | Migrasi `0012_cloudflare_integration.sql` & repo `cloudflare_config` + `secrets` | `DONE` |
| **CF-02** | `@expert-developer` + `@security-auditor` | Modul `cloudflare.rs` (AES-256-GCM seal/open, 32-hex validator, masking, Edge WAF/Cache/DNS API) | `DONE` |
| **CF-03** | `@expert-developer` | Hook IPS Ban/Unban di `security_suite.rs` & Auto DNS A-Record di `sites.rs` | `DONE` |
| **CF-04** | `@ui-ux-engineer` | Tab **Cloudflare Edge**, preset **Cloudflare R2** di `BackupsPage.tsx`, & checkbox **Auto DNS** di `SitesPage.tsx` | `DONE` |
| **CF-05** | `@qa-engineer` + `@infra-engineer` | Test, cross-compile `panel-api`, deploy VPS + migrasi `0012`, live QA | `DONE` |
