# FIX Record: SSH Key TTL (Masa Aktif) & Sinkronisasi Highlight Cloudflare Security Level

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-22` |
| **Severity** | `P2` (UI/UX Sync Bug & Security Hardening — SSH Key TTL) |
| **Branch** | `main` |
| **Agen Pelaksana** | `@task-planner` → `@ui-ux-engineer` → `@db-architect` → `@expert-developer` → `@security-auditor` |
| **Status** | `VERIFIED & DEPLOYED` |

---

## 1. Gejala (Before)
1. **Tab Cloudflare Edge:** Tombol **Under Attack Mode** selalu tersorot warna oranye statis meskipun **Normal (Medium)** sedang aktif di Cloudflare.
2. **Tab SSH Public Keys:** Belum ada opsi masa aktif (TTL / tanggal kedaluwarsa) saat menambahkan SSH key dan belum ada auto-revoke dari `authorized_keys`.

## 2. Ringkasan Perubahan (Surgical Diff)

| File | Perubahan |
| :--- | :--- |
| `crates/db/migrations/0017_ssh_keys_expires_at.sql` *(NEW)* | Tambah kolom `expires_at TIMESTAMPTZ` + partial index `idx_ssh_keys_expires_at`. |
| `crates/db/src/hosting.rs` | Tambah `expires_at` pada `SshKeyRow`, update `list_ssh_keys`/`create_ssh_key`, tambah `purge_expired_ssh_keys`. |
| `apps/panel-api/src/hosting.rs` | Tambah `ttl_hours: Option<i64>` (`0`/permanen atau `1..=8760` jam) pada `CreateSshKeyReq`, hitung & simpan `expires_at`. |
| `apps/panel-api/src/worker.rs` | Auto-purge SSH key kedaluwarsa tiap 30 detik + resync `authorized_keys` via `agent_client::sync_ssh_keys`. |
| `apps/panel-api/src/cloudflare.rs` | `get_config` mengambil nilai aktual `GET /zones/{zone_id}/settings/security_level` secara fail-safe. |
| `frontend/src/api.ts` | Tambah `security_level` pada `CloudflareConfigStatus`, `expires_at` pada `SshKeyItem`, dan `ttl_hours` pada `createSshKey`. |
| `frontend/src/pages/FirewallSshPage.tsx` | Tambah dropdown **Masa Aktif** (`Permanen`, `1 Jam`, `24 Jam`, `7 Hari`, `30 Hari`, `90 Hari`) + badge `Permanen` / `Kedaluwarsa`. |
| `frontend/src/pages/SecuritySuiteTabs.tsx` | Sinkronisasi badge & highlight aktif: **Under Attack Mode** oranye hanya saat `under_attack`, **Normal (Medium)** hijau `--status-safe` saat mode normal. |

## 3. Bukti Verifikasi & Keamanan (After)
- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (89 passed, 0 failed)**
- `cd frontend && npm run build`: **PASS (`tsc --noEmit` + Vite `index-DZUtdIK4.js`, 0 errors)**
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p panel-api`: **PASS (17.55s)**
- Live VPS (`139.190.105.108`): Migrasi `0017` sukses (`expires_at` + partial index aktif), seluruh 7 layanan `active`, `cpanelrust.webmu.dev` memuat `index-DZUtdIK4.js` (`HTTP 200`), neighbor sites (`chat.webmu.dev`, `teswp.webmu.dev`, `tesnode.webmu.dev`) semua `HTTP 200`.
- **Security Self-Check (Guardrail 11):** **`SAFE (7/7 poin terverifikasi)`** — `require_admin` tetap wajib, token Cloudflare tetap dikirim via `curl -K -` (stdin), `ttl_hours` tervalidasi ketat `1..=8760`, 0 dependensi baru.
