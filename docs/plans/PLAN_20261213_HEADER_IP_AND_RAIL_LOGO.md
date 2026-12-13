# Task Plan & Scope: Brand Logo on Collapsed Sidebar Rail & Dynamic Server IP Badge in Header

| Field | Nilai |
| :--- | :--- |
| **ID Rencana** | `PLAN_20261213_HEADER_IP_AND_RAIL_LOGO` |
| **Tanggal** | `2026-12-13` |
| **Proyek** | CPanelRust (`/Users/cakiphin/projects/CPanelRust`) |
| **Severity** | `P2` (UI/UX Polish & Operational Visibility) |
| **Status** | `APPROVED` |
| **Specialist Estafet** | `@ui-ux-engineer` → `@task-planner` → `@expert-developer` |

---

## 1. Masalah & Solusi

1. **Sidebar Collapsed (`w-[68px]`) Menyembunyikan Logo:**
   - Saat sidebar dilipat (`collapsed === true`), header rail `h-16` di `AppShell.tsx` akan menampilkan logo `/logo.png` (`w-8 h-8`) tepat di tengah (*center-aligned*, klik logo juga membuka sidebar), sedangkan tombol expand `[>]` (`w-10 h-10`) muncul rapi di sisi kiri Top Header sebelum judul halaman (`hidden md:flex`). Mobile Drawer juga diberi `/logo.png` di samping teks `CPanelRust`.
2. **IP Server Dinamis pada Top Header:**
   - `apps/panel-api/src/auth.rs` menyediakan `server_ip()` (di-cache `OnceLock`, prioritas `PANEL_PUBLIC_IP` env → kernel UDP route lookup `1.1.1.1:80`, 0 hardcode & 0 paket jaringan) dan menyertakannya pada response `auth::login` & `auth::me`.
   - `AppShell.tsx` menampilkan badge IP Server interaktif (klik untuk menyalin ke clipboard dengan indikator `Check` 2 detik), menggunakan 100% Semantic Design Tokens (Dark/Light WCAG AA) dan responsif tanpa overflow di `360×800` maupun `1440×900`.

---

## 2. Penguncian Scope File (In-Scope vs Out-of-Scope)

### ✅ In-Scope File Whitelist (6 File)
1. `docs/plans/PLAN_20261213_HEADER_IP_AND_RAIL_LOGO.md` *(NEW)*
2. `apps/panel-api/src/auth.rs` *(EDIT)*
3. `frontend/src/api.ts` *(EDIT)*
4. `frontend/src/App.tsx` *(EDIT)*
5. `frontend/src/components/AppShell.tsx` *(EDIT)*
6. `docs/fixes/FIX_20261213_HEADER_IP_AND_RAIL_LOGO.md` *(NEW)*

### 🚫 Out-of-Scope
- Seluruh halaman lain (`DashboardPage`, `SitesPage`, `DatabasesPage`, dst.), `agentd`, `crates/*`, Nginx, dan database schema.

---

## 3. WBS & Verifikasi
- **WBS-1:** Dokumen Plan ini.
- **WBS-2:** `server_ip()` + `"server_ip"` pada `auth::login` & `auth::me` + unit test di `apps/panel-api/src/auth.rs`.
- **WBS-3:** `SessionInfo.server_ip` (`api.ts`), prop `serverIp` (`App.tsx`), Logo collapsed rail + expand button + Server IP badge klik-salin (`AppShell.tsx`).
- **WBS-4:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cd frontend && npm run build`, `cargo zigbuild -p panel-api`.
- **WBS-5:** Deploy `panel-api` + `frontend/dist` ke VPS `139.190.105.108`, verifikasi live, tulis `FIX_*.md`, commit & push ke `origin/main`.
