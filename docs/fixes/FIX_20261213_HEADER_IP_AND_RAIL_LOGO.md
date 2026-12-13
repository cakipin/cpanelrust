# FIX Record: Brand Logo on Collapsed Sidebar Rail & Dynamic Server IP Badge in Header

| Field | Nilai |
| :--- | :--- |
| **Tanggal** | `2026-12-13` |
| **Severity** | `P2` (UI/UX Polish & Operational Visibility) |
| **Rencana Terkait** | `docs/plans/PLAN_20261213_HEADER_IP_AND_RAIL_LOGO.md` |
| **Branch** | `main` |
| **Agen Pelaksana** | `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |
| **Status** | `VERIFIED & DEPLOYED` |

---

## 1. Gejala (Before)
1. Saat sidebar desktop dilipat (*collapsed*, lebar `68px`), logo `/logo.png` hilang total dan hanya menyisakan tombol `[>]` di pojok kiri atas; Mobile Drawer juga belum menampilkan logo.
2. Top Header belum menampilkan IP server untuk memudahkan admin melihat/menyalin IP VPS saat konfigurasi DNS atau SSH.

## 2. Ringkasan Perubahan (Surgical Diff & Callers)

| File | Perubahan (Before → After) | Callers Dicek |
| :--- | :--- | :--- |
| `apps/panel-api/src/auth.rs` | Tambah `detect_server_ip()` + `server_ip()` (`OnceLock`, prioritas `PANEL_PUBLIC_IP` → kernel UDP route lookup `1.1.1.1:80`, 0 hardcode & 0 paket keluar), sertakan `"server_ip"` pada `auth::login` & `auth::me` + unit test `server_ip_is_none_or_valid_ip`. | `frontend/src/api.ts` |
| `frontend/src/api.ts` | Tambah `server_ip?: string \| null;` pada `SessionInfo`. | `frontend/src/App.tsx` |
| `frontend/src/App.tsx` | Teruskan `serverIp={session.server_ip}` ke `<AppShell />`. | `frontend/src/components/AppShell.tsx` |
| `frontend/src/components/AppShell.tsx` | Saat `collapsed`, header rail `h-16` menampilkan `/logo.png` (`w-8 h-8`) center-aligned (klik untuk buka sidebar) dan tombol `[>]` muncul di Top Header kiri; Mobile Drawer menampilkan `/logo.png`; Top Header kanan menampilkan **Server IP Badge** interaktif (klik untuk menyalin IP dengan ikon `Check` 2 detik, 100% Semantic Design Tokens `--bg-canvas`, `--border-subtle`, `--status-safe`, responsif bebas overflow). | `frontend/src/App.tsx` |

## 3. Bukti Verifikasi & Keamanan (After)
- `cargo fmt --all -- --check`: **PASS (0 diffs)**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings, MSRV 1.75)**
- `cargo test --workspace`: **PASS (85 passed, 0 failed)**
- `cd frontend && npm run build`: **PASS (`tsc --noEmit` + Vite `index-Be2yLwXl.js`, 0 errors)**
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p panel-api`: **PASS (16.24s)**
- Live VPS (`139.190.105.108`): `cpanelrust-api`, `cpanelrust-agentd`, `nginx`, `postgresql`, `mariadb` seluruhnya **`active`**; `cpanelrust.webmu.dev` memuat `index-Be2yLwXl.js` (**`HTTP 200`**), `/logo.png` (**`HTTP 200 image/png`**), neighbor sites (`chat.webmu.dev`, `teswp.webmu.dev`, `tesnode.webmu.dev`) semua **`HTTP 200`**.
- **Security Self-Check (Guardrail 11):** **`SAFE (7/7 poin terverifikasi)`** — `server_ip` hanya dikembalikan pada sesi terautentikasi (`auth::login` & `auth::me`), validasi `IpAddr`, 0 hardcoded hex/secret, 0 dependensi baru.
