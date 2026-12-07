# Action Plan: Time-Series Resource History & Grafik CPU/RAM (Opsi 2)

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah fitur baru lintas layer (background sampler di `panel-api`, endpoint API baru `GET /api/v1/system/stats/history`, serta komponen grafik SVG di `frontend`), menyentuh > 3 file, dan menambah kontrak API baru.
- **Confidence Score:** `0.95`

---

## 1. Background & Tujuan
Saat ini `CPanelRust` sudah membaca metrik CPU dan RAM secara real-time dari OS melalui `sysinfo` di `crates/sys-os/src/metrics.rs` dan menampilkannya sebagai *snapshot* tunggal pada `GET /api/v1/system/stats` di `DashboardPage.tsx`.
Pengguna membutuhkan **grafik histori resource CPU dan RAM** agar tren penggunaan resource host dapat dipantau dari waktu ke waktu (bukan sekadar angka sesaat yang hilang saat halaman di-refresh).

### Pelajaran dari `docs/ERROR_REGISTRY.md`
- Berkas `docs/ERROR_REGISTRY.md` belum tersedia di root `docs/` pada repo ini; seluruh aturan anti-regresi standar tetap berlaku:
  - Dilarang mengubah signature atau payload `GET /api/v1/system/stats` yang sudah ada.
  - Dilarang menggunakan hardcoded hex colors pada komponen UI baru; wajib memakai semantic CSS variables (`--bg-surface`, `--text-primary`, `--accent-primary`, dll.).
  - Tidak ada `window.alert` / `confirm` native.

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil pencarian `rg -n "systemStats|/system/stats"` di seluruh repo:

| Simbol / Endpoint | Lokasi Pemanggil | Kontrak yang Wajib Dijaga |
| :--- | :--- | :--- |
| `GET /api/v1/system/stats` | `apps/panel-api/src/main.rs#L79` | Tetap mengembalikan JSON snapshot (`hostname`, `os`, `uptime_secs`, `cpu_percent`, `cpu_count`, `mem_used`, `mem_total`, `load`, `disks`, `agent_connected`, `agent_version`). |
| `api.systemStats()` | `frontend/src/api.ts#L355` | Signature `() => Promise<SystemStats>` tidak boleh berubah. |
| `DashboardPage` | `frontend/src/pages/DashboardPage.tsx#L31` | Tetap menampilkan kartu CPU, RAM, Status Layanan, Penyimpanan Host, dan Antrean Job Terbaru tanpa regresi. |

---

## 3. Scope File (In-Scope vs Out-of-Scope)

### In-Scope Whitelist
1. `apps/panel-api/src/state.rs` — Menambahkan *in-memory bounded ring buffer* (misal `VecDeque<MetricSample>` berkapasitas 360 sampel / 1 jam pada interval 10 detik, dibungkus `Arc<RwLock<...>>`) agar tidak membebani PostgreSQL dengan write time-series setiap 10 detik.
2. `apps/panel-api/src/main.rs` — Menjalankan background task `tokio::spawn` untuk sampling berkala `agent_client::get_host_metrics` dan mendaftarkan route `GET /api/v1/system/stats/history`.
3. `apps/panel-api/src/system.rs` — Menambahkan handler `stats_history` dengan query parameter `limit` / `window` (default 60–360 titik).
4. `frontend/src/api.ts` — Menambahkan type `SystemStatsSample` / `SystemStatsHistoryResponse` dan method `api.systemStatsHistory(limit)`.
5. `frontend/src/components/ResourceChart.tsx` — Komponen grafik SVG ringan (*zero external heavy chart library*) untuk tren CPU (%) & RAM (%) dengan tooltip hover, 4 UI States (*Loading, Empty, Error, Success*), serta dukungan Dark/Light Mode via CSS tokens.
6. `frontend/src/pages/DashboardPage.tsx` — Integrasi `ResourceChart` + auto-refresh berkala (opsional toggle/interval 10 detik saat tab aktif).

### Out-of-Scope Frozen Boundary
- `crates/sys-os/src/metrics.rs` (sudah real dan stabil).
- `apps/agentd/*` (tidak perlu diubah).
- Skema PostgreSQL / migrasi DB (`crates/db/migrations/*`) — tidak diubah karena histori disimpan di *in-memory ring buffer* `panel-api` agar zero DB write overhead.
- Halaman lain (`SitesPage`, `DatabasesPage`, `DockerPage`, `FirewallSshPage`, `BackupsPage`, `AuditPage`, `AdminAreaPage`).

---

## 4. Matriks Tiket WBS per Subagent

| Urutan | Subagent | Tugas Spesifik | Status |
| :---: | :--- | :--- | :---: |
| **1** | `@task-planner` | Menyusun Action Plan, Blast-Radius Matrix, dan mengunci Scope Whitelist di `docs/plans/PLAN_20261207_RESOURCE_METRICS_HISTORY.md`. | `DONE` |
| **2** | `@system-analyst` | Mendefinisikan kontrak API `GET /api/v1/system/stats/history` (query `limit`, response `{ items: [{ ts, cpu_percent, mem_used, mem_total, load_one }] }`). | `TODO` |
| **3** | `@db-architect` | *Skipped* (menggunakan bounded in-memory ring buffer di `AppState`, tanpa perubahan skema DB). | `SKIPPED` |
| **4** | `@expert-developer` | Implementasi ring-buffer sampler di `panel-api` (`state.rs`, `main.rs`, `system.rs`) + `api.ts` + integrasi `DashboardPage.tsx`. | `TODO` |
| **5** | `@ui-ux-engineer` | Review & polish `ResourceChart.tsx` (geometri 360x800 & 1440x900, WCAG AA, CSS tokens, 4 UI States). | `TODO` |
| **6** | `@qa-engineer` | `cargo check` / `cargo test`, `npm run build`, verifikasi `GET /api/v1/system/stats/history`, dan Neighbor Regression Sweep. | `TODO` |
| **7** | `@security-auditor` | Audit `require_host_admin` pada endpoint baru, validasi batas `limit` (anti-DoS), dan `git diff` Security Self-Check. | `TODO` |
| **8** | `@infra-engineer` | Deploy ke Staging + Hard Stop untuk QA User. | `TODO` |

---

## 5. Neighbor Regression Test List (Minimal 3 Fitur Tetangga)
1. **Snapshot `GET /api/v1/system/stats`:** Kartu CPU Usage, Memori (RAM), Status Layanan, dan Penyimpanan Host tetap tampil akurat.
2. **Antrean Job Terbaru (`GET /api/v1/jobs`):** Daftar job di `DashboardPage.tsx` tetap ter-load tanpa error.
3. **Audit Log (`GET /api/v1/audit`) & Sites (`GET /api/v1/sites`):** Navigasi dari Dashboard ke halaman tetangga tetap normal tanpa console/network error.

---

## 6. Acceptance Criteria
- Endpoint `GET /api/v1/system/stats/history` hanya dapat diakses oleh `HostAdmin` (`403 Forbidden` untuk non-admin).
- Ring-buffer memiliki kapasitas maksimum tetap (misal `360` sampel) sehingga penggunaan memori konstan dan tidak pernah *leak*.
- Grafik CPU & RAM tampil responsif di desktop (`1440x900`) maupun mobile (`360x800`) dalam Dark & Light mode.
- `cargo check` dan `npm run build` lulus dengan **0 error**.
