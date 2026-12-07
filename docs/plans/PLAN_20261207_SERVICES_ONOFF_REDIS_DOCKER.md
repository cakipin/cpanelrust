# PLAN: Services On/Off Control (Start/Stop/Restart) + Aktivasi Redis & Docker

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK` *(ubah proto `RestartServiceRequest`, backend `agentd`/`panel-api`, UI `AdminAreaPage.tsx`, + instalasi `redis-server` & `docker.io` di VPS)*
- **Status:** `DONE`

---

## 1. Tujuan
1. Menambahkan kontrol **Start (On) / Stop (Off) / Restart** pada **Services Control** di `Settings ➔ Instance & Services` (dengan proteksi Anti-Lockout: `nginx` & `postgresql` hanya boleh `Restart` agar panel tidak mati sendiri).
2. Memasang dan mengaktifkan **`redis-server`** (`maxmemory 64mb`, `bind 127.0.0.1` only) serta **`docker.io`** (`/var/run/docker.sock`) di VPS `139.190.105.108` agar ke-6 service (`nginx`, `php-fpm`, `postgresql`, `mariadb`, `redis`, `docker`) berjalan **`active`** 100%.

## 2. In-Scope Whitelist
- `docs/plans/PLAN_20261207_SERVICES_ONOFF_REDIS_DOCKER.md`
- `crates/proto/proto/agent.proto`
- `apps/agentd/src/service.rs`
- `apps/panel-api/src/agent_client.rs`
- `apps/panel-api/src/admin.rs`
- `frontend/src/api.ts`
- `frontend/src/pages/AdminAreaPage.tsx`

## 3. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **SVC-01** | `@expert-developer` + `@ui-ux-engineer` | Tambah `action` (`start`/`stop`/`restart`) + Anti-Lockout di `agent.proto`, `agentd`, `panel-api`, `api.ts`, & tombol On/Off di `AdminAreaPage.tsx` | `DONE` |
| **SVC-02** | `@qa-engineer` | `cargo test`, `cargo zigbuild` (`agentd` + `panel-api`), `npm run build` (`0 error`) | `DONE` |
| **SVC-03** | `@infra-engineer` | Install & aktifkan `redis-server` (`maxmemory 64mb`) + `docker.io` di VPS, deploy binaries + UI, verifikasi ke-6 service `active` & 0 error | `DONE` |
