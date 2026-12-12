# PLAN_20261213_AI_SECURITY_AUDIT_CLOUDFLARE

- **Tanggal:** 2026-12-13
- **Jalur:** `FULL TRACK` (`0 → 1 → 2 → 3 → 4 → 5 → 6 → 7`)
- **Alasan Klasifikasi:** Fitur baru end-to-end dengan migrasi DB baru (`0013_ai_security_audit.sql`), kontrak gRPC baru (`CollectSecuritySignals`), endpoint REST baru (`/api/v1/security/ai-audit/*`), integrasi eksternal Cloudflare Workers AI, dan komponen UI tab baru (> 3 file).
- **Confidence Score:** `0.96` (seluruh pola enkripsi `db::crypto`, `curl -K -` Cloudflare API v4, dan tab `FirewallSshPage` sudah terverifikasi fisik di repo).
- **Agen Penyusun:** `@task-planner` (kolaborasi desain `@llm-architect` & `@security-auditor`)
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

---

## 1. Background, Tujuan & Hard Constraints (Riwayat `docs/fixes/`)

### Tujuan
Menghadirkan fitur **AI Security Audit** di menu **Firewall & SSH** yang memadukan:
1. **Deterministic Host Security Scanner (`agentd`):** Mengumpulkan sinyal keamanan nyata dari VPS secara cepat & hemat RAM (< 250 ms, 0% beban LLM di VPS): top penyerang Nginx (`403`/`404`/`500`), status UFW & port terbuka, gagal login panel/SSH, file mencurigakan di `/var/www` (mis. `.php` di `wp-content/uploads`, permission `0777`, indikasi webshell `eval(base64_decode`), status SSL site, dan kesehatan memori/swap.
2. **Cloudflare Workers AI Analyzer (`panel-api`):** Mengirim payload telemetri yang sudah **di-redact bebas secret/PII** ke `https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/{model}` (default `@cf/meta/llama-3.1-8b-instruct-fast`, pilihan `@cf/qwen/qwen2.5-coder-32b-instruct`) dengan output **Strict JSON** (`security_score` 0–100, ringkasan eksekutif, daftar temuan `critical`/`high`/`medium`/`low`, bukti, dan rekomendasi mitigasi).
3. **Human-in-the-Loop UI (`AiSecurityAuditTab.tsx`):** Menampilkan skor keamanan, riwayat audit terpaginasi, konfigurasi Account ID / Workers AI Token (reuse `cloudflare_config` atau token khusus Workers AI), serta tombol aksi cepat terkonfirmasi (`ConfirmModal`: **Ban IP ke IPS** / **Aktifkan Cloudflare Under Attack**) tanpa eksekusi otomatis sepihak.

### Pelajaran & Hard Constraints dari `docs/fixes/`
- **`FIX_20261206_ORPHAN_SECRETS_DELETE.md`:** Rotasi/hapus token di tabel `secrets` wajib menghapus row `secrets` lama dalam transaksi yang sama (0 orphan secret).
- **`FIX_20261208_CI_CLIPPY_AND_BACKUP_LOCK.md`:**
  - Wajib lolos `cargo fmt --check` dan `cargo clippy --workspace --all-targets -- -D warnings` dengan **MSRV `1.75`** (`clippy.toml` — dilarang memakai `is_none_or`).
  - Wajib pasang single-flight guard `AtomicBool` (`AI_AUDIT_BUSY` ➔ HTTP `409 ai_audit_already_running`) agar double-click tidak membakar kuota Neurons Cloudflare.
- **`FIX_20261208_FILE_MANAGER_CF_WAF_B64.md`:** Batas keras **< 1.000 baris per file** — wajib membuat modul terpisah (`ai_audit.rs`, `sec_scan.rs`, `AiSecurityAuditTab.tsx`), dilarang menumpuk kode ke `SecuritySuiteTabs.tsx` (`787` baris) atau `cloudflare.rs` (`475` baris).
- **`FIX_20261208_VPS_RAM_CPU_OPTIMIZATION.md`:** Scanner lokal di `agentd` wajib *bounded* (maks 2.000 baris akhir log Nginx, skip `node_modules`/`.git`/`.next`, baca maks 64 KB per file PHP di `uploads`, maks 50 file sampel) agar RAM VPS `956 MiB` tetap stabil.
- **Aturan Operasional VPS:** Tabel baru PostgreSQL wajib `OWNER TO rustpanel_app`, dan setiap update `agentd` wajib me-restart **`cpanelrust-agentd` DAN `cpanelrust-api`** (`Requires=`).

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `rg` terhadap seluruh simbol yang beririsan:

| Simbol / Tabel / File | Pemanggil Saat Ini (*Callers*) | Dampak & Jaminan Backward-Compatibility |
|---|---|---|
| Tabel `cloudflare_config` (`0012_cloudflare_integration.sql`) | `crates/db/src/security.rs` (`get_cloudflare_config`, `upsert_cloudflare_config`, `get_cloudflare_secret`), `apps/panel-api/src/cloudflare.rs` | **100% Aman:** Kolom baru (`ai_token_secret_id`, `ai_model`) ditambahkan via `ALTER TABLE ... ADD COLUMN IF NOT EXISTS` dengan `DEFAULT` aman; kontrak `CloudflareEdgeTab` tidak berubah. |
| `crates/proto/proto/agent.proto` (`service AgentService`) | `apps/agentd/src/service.rs`, `apps/panel-api/src/agent_client.rs` | **Additive Only:** Menambah RPC baru `CollectSecuritySignals` di akhir service tanpa mengubah nomor tag atau signature RPC yang sudah ada. |
| `FirewallSshPage` (`frontend/src/pages/FirewallSshPage.tsx` — `508` baris) | `frontend/src/App.tsx` (baris 115) | Props `{ onToast }` tetap identik; hanya menambah 1 tab pill ke-6 (`"ai_audit"` ➔ `<AiSecurityAuditTab onToast={onToast} />`). |
| `api` object (`frontend/src/api.ts` — `865` baris) | Seluruh halaman `frontend/src/pages/*.tsx` | **Additive Only:** Hanya menambah method `aiAuditConfigGet`, `aiAuditConfigUpdate`, `aiAuditRunsList`, `aiAuditTrigger`, `aiAuditDelete` (~35 baris, total ~900 baris `< 1000`). |

---

## 3. Scope File (Whitelist vs Frozen Boundary)

### ✅ In-Scope Whitelist (11 File — Seluruh File Baru/Diubah `< 1.000` Baris)
1. `crates/db/migrations/0013_ai_security_audit.sql` *(BARU)* — tambah kolom opsional `ai_token_secret_id` & `ai_model` pada `cloudflare_config`, serta tabel `ai_security_audits` (`id`, `score`, `model`, `summary`, `findings_json`, `raw_signals_json`, `duration_ms`, `status`, `created_by`, `created_at` + index `created_at DESC`).
2. `crates/db/src/security.rs` (`275` ➔ ~`390` baris) — query CRUD untuk konfigurasi AI token/model (dengan penghapusan secret lama bebas orphan) & riwayat `ai_security_audits` (`LIMIT 50`).
3. `crates/proto/proto/agent.proto` (`738` ➔ ~`760` baris) — tambah `CollectSecuritySignalsRequest`, `CollectSecuritySignalsResponse`, dan `rpc CollectSecuritySignals`.
4. `apps/agentd/src/sec_scan.rs` *(BARU, ~`230` baris)* + `apps/agentd/src/main.rs` + `apps/agentd/src/service.rs` (+15 baris delegasi tipis) — pengumpul sinyal keamanan host yang ter-sanitasi & bounded.
5. `apps/panel-api/src/agent_client.rs` (+18 baris) — client helper `collect_security_signals`.
6. `apps/panel-api/src/ai_audit.rs` *(BARU, ~`380` baris)* + `apps/panel-api/src/main.rs` (+12 baris route) — single-flight `AI_AUDIT_BUSY`, redaksi secret/PII, pemanggilan Cloudflare Workers AI via `curl -K -` stdin (Anti-SSRF dikunci ke `https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/{model}`), parser JSON tahan banting + fallback deterministik bila API gagal, RBAC `require_admin` (`SystemAdmin` + 2FA), dan pencatatan `audit_events`.
7. `frontend/src/api.ts` (`865` ➔ ~`905` baris) — tipe TypeScript & fungsi API client `aiAudit*`.
8. `frontend/src/pages/AiSecurityAuditTab.tsx` *(BARU, ~`420` baris)* — UI Tab AI Security Audit: kartu skor 0–100, konfigurasi Account ID + Model + opsional Dedicated Workers AI Token, tombol **Run AI Audit** (dengan spinner), daftar temuan ber-badge severity + tombol mitigasi konfirmasi (`ConfirmModal` **Ban IP ke IPS**), paginasi & hapus riwayat, 4 UI States (*Loading, Empty, Error + Retry, Success*), 100% Semantic CSS Tokens (`var(--*)`, 0 hardcoded hex, 0 `alert()`/`confirm()`).
9. `frontend/src/pages/FirewallSshPage.tsx` (`508` ➔ ~`525` baris) — tambah tab `"ai_audit"` (`AI Security Audit`).

### ❄️ Out-of-Scope (Frozen Boundary — DILARANG DISENTUH)
- `apps/agentd/src/backup_mgr.rs`, `apps/panel-api/src/backup_sync.rs`, `apps/panel-api/src/file_mgr.rs`, `apps/panel-api/src/hosting.rs`.
- `frontend/src/pages/SecuritySuiteTabs.tsx` (tetap beku di `787` baris).
- Live tenant sites (`teswp.webmu.dev`, `tesnode.webmu.dev`) & Docker container `cr_tes_tesdocker_app`.

---

## 4. Desain Keamanan AI & Kontrak API (`@llm-architect` + `@security-auditor`)

### Guardrails OWASP LLM01 & Secret Hygiene
1. **Zero Secret Transmission:** `sec_scan.rs` & `ai_audit.rs` memfilter baris yang mengandung `password`, `secret`, `token`, `authorization`, `cookie`, `DB_PASSWORD`, atau key privat sebelum keluar dari VPS.
2. **Prompt-Injection Sandbox:** Seluruh data log/path dibatasi karakter ASCII aman (`max 160 chars/item`), dibungkus dalam `<untrusted_telemetry_json>...</untrusted_telemetry_json>`, dengan instruksi sistem eksplisit bahwa isi tag adalah data pasif yang tidak boleh mengubah format output maupun menyuntikkan perintah.
3. **Allowlist Model ID (Anti-Path Traversal / SSRF):** Hanya model yang di-whitelist yang diizinkan:
   - `@cf/meta/llama-3.1-8b-instruct-fast` *(Default — sangat cepat & hemat Neurons)*
   - `@cf/meta/llama-3.3-70b-instruct-fp8-fast` *(Deep reasoning)*
   - `@cf/qwen/qwen2.5-coder-32b-instruct` *(Tajam untuk analisis pola kode/webshell/Nginx)*
4. **Human-in-the-Loop:** AI tidak pernah mengeksekusi `ufw`, `rm`, atau `ban_ip` secara langsung. Tombol mitigasi di UI wajib membuka `ConfirmModal` dan memanggil endpoint IPS/Cloudflare resmi yang sudah tervalidasi.

### Kontrak Endpoint Baru (Seluruhnya Wajib `SystemAdmin` + 2FA + CSRF)
- `GET  /api/v1/security/ai-audit/config` ➔ `{ configured, account_id_masked, has_shared_cf_token, has_dedicated_ai_token, model, available_models }`
- `PUT  /api/v1/security/ai-audit/config` ➔ `{ account_id?, ai_api_token?, clear_dedicated_token?, model }`
- `GET  /api/v1/security/ai-audit/runs` ➔ `{ items: AiAuditRunItem[] }` (maks 50 terbaru)
- `POST /api/v1/security/ai-audit/runs` ➔ jalankan scan `agentd` + analisis Workers AI + simpan hasil (HTTP `409` bila sedang berjalan)
- `DELETE /api/v1/security/ai-audit/runs/{id}` ➔ hapus baris riwayat audit + catat ke `audit_events`

---

## 5. Matriks Tiket Work Breakdown Structure (WBS)

| ID Tiket | Spesialis | Deskripsi Tugas | Deliverables | Status |
|---|---|---|---|---|
| **WBS-1** | `@db-architect` | Buat migrasi `0013_ai_security_audit.sql` & fungsi repo di `crates/db/src/security.rs` (termasuk anti-orphan secret rotation). | `0013_ai_security_audit.sql`, `security.rs` | `DONE` |
| **WBS-2** | `@expert-developer` | Tambah RPC `CollectSecuritySignals` di `agent.proto` & implementasi scanner host ringan/bounded di `apps/agentd/src/sec_scan.rs`. | `agent.proto`, `sec_scan.rs`, `service.rs`, `agent_client.rs` | `DONE` |
| **WBS-3** | `@llm-architect` + `@expert-developer` | Implementasi `apps/panel-api/src/ai_audit.rs` (redaksi PII/secret, prompt anti-injection, pemanggilan Workers AI `curl -K -`, parser JSON ketat, single-flight lock, route di `main.rs`). | `ai_audit.rs`, `main.rs` | `DONE` |
| **WBS-4** | `@ui-ux-engineer` + `@expert-developer` | Implementasi `AiSecurityAuditTab.tsx` (4 UI States, Semantic Tokens, `ConfirmModal` mitigasi 1-klik Ban IP, pagination riwayat) & integrasi tab di `FirewallSshPage.tsx` + `api.ts`. | `AiSecurityAuditTab.tsx`, `FirewallSshPage.tsx`, `api.ts` | `DONE` |
| **WBS-5** | `@qa-engineer` + `@security-auditor` | Jalankan `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `npm run build`, audit 7 poin keamanan & Neighbor Regression Sweep. | Bukti `0 error` & Security Self-Check `SAFE` | `DONE` |
| **WBS-6** | `@infra-engineer` | Cross-compile `zigbuild`, jalankan migrasi `0013` (`OWNER TO rustpanel_app`), deploy ke VPS `139.190.105.108`, restart `agentd` + `panel-api`, verifikasi live & **Hard Stop**. | Live URL ready untuk QA User | `DONE` |

---

## 6. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib Diuji `@qa-engineer`)
1. **Tab `WAF & IPS` (`SecuritySuiteTabs.tsx`):** Memastikan daftar banned IP & simpan aturan WAF tetap berfungsi normal, serta tombol *"Ban IP"* dari rekomendasi AI benar-benar menyinkronkan IP ke UFW + Nginx IPS.
2. **Tab `Cloudflare Edge` (`SecuritySuiteTabs.tsx`):** Memastikan penambahan kolom `ai_token_secret_id` & `ai_model` pada `cloudflare_config` tidak merusak `GET/PUT /api/v1/security/cloudflare` maupun `Test Connection` / `Purge Cache`.
3. **Tab `Firewall (UFW)` & `WireGuard VPN` (`FirewallSshPage.tsx`):** Memastikan perpindahan antar-6 tab bebas crash, bebas console/network error, dan responsif pada `360×800` & `1440×900` (Light & Dark Mode).
4. **Live Tenant Sites & Memory Ceiling:** `https://teswp.webmu.dev/` = `HTTP 200`, `https://tesnode.webmu.dev/` = `HTTP 200`, `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`, dan RSS `panel-api`/`agentd` tetap `< 15 MB`.

### Acceptance Criteria
- [x] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `npm run build` lulus **0 error / 0 warning**.
- [x] Seluruh file yang dibuat/diubah berukuran **< 1.000 baris**.
- [x] Token Cloudflare Workers AI tidak pernah muncul di response API, log, maupun `ps aux` (`curl -K -` stdin + AES-256-GCM).
- [x] Klik **Run AI Audit** menghasilkan skor keamanan `0–100` beserta temuan nyata dari VPS dalam format kartu yang rapi, tersimpan di riwayat PostgreSQL, dan menolak request paralel dengan HTTP `409`.
