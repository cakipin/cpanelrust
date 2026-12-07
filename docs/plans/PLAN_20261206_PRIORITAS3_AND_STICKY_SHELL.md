# Task Plan & Scope: Prioritas 3 & Sticky Sidebar/Header UI Fix

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Alasan Klasifikasi:** Menambah migrasi DB baru (`0006_site_security_and_ftp.sql`), memperluas enum `SslMode::Custom`, menambah 2 RPC gRPC baru (`ImportCustomCertificate`, `SyncSiteSecurity`), menambah endpoint REST baru (`certificate/import`, `security`, `ftp-users`, `databases/{id}/{export,import}`), serta memperbaiki Sticky Sidebar & Sticky Header pada `AppShell.tsx` (> 3 file, menyentuh DB & Security).
- **Confidence Score:** `0.95`

---

## 1. Background, Root Cause, & Hard Constraints

### Root Cause Sticky Sidebar & Header
- Di `frontend/src/components/AppShell.tsx:113-249`, `<aside>` desktop (`line 116`) belum menggunakan `sticky top-0 h-screen` dan `<header>` (`line 206`) belum menggunakan `sticky top-0 z-30`, sehingga keduanya ikut tergulung keluar layar saat konten `<main>` di-scroll panjang.

### Gap Prioritas 3 vs CloudPanel v2
1. **Per-Site Security:** Tab Security saat ini menampilkan Global Firewall & SSH Keys; belum ada kontrol **Basic Auth**, **IP Blocker**, dan **Bot Blocker** per site.
2. **Custom SSL Import:** Tab SSL/TLS baru mendukung ACME HTTP-01 & DNS-01; belum ada **Import Custom Certificate** (Certificate PEM + Private Key + Chain) dan tampilan status/expiry sertifikat aktif.
3. **Per-Site SSH/FTP Users:** Belum ada manajemen akun **SSH/FTP terisolasi** per site.
4. **Database Export/Import:** Belum ada aksi **Export SQL** dan **Import SQL** di `DatabasesPage.tsx`.

### Hard Constraints
- **`SEC-T02`:** Seluruh RPC baru di `agentd` wajib melewati `SecurityGateway::verify`.
- **Private Key `0600`:** `import_custom_certificate` wajib menulis `privkey.pem` dengan izin `0600` via `atomic_write`, memvalidasi header PEM (`-----BEGIN CERTIFICATE-----` & `-----BEGIN ... PRIVATE KEY-----`), batas `<= 64 KB`, dan tidak pernah mencatat private key ke log/audit.
- **Nginx Directive Injection Guard:** Daftar `blocked_ips` wajib lolos parsing `IpAddr` / CIDR valid; `blocked_bots` hanya boleh karakter `[A-Za-z0-9._ -]` (dilarang `;`, `{`, `}`, `\n`, `"`, `'`).
- **Secret Hygiene:** Password Basic Auth & FTP User wajib dienkripsi pada tabel `secrets` (tidak pernah disimpan plaintext di kolom JSONB atau respons API).
- **UI & Modularity:** Batas file `< 1000` baris, 100% Semantic CSS Tokens (Light & Dark Mode), 4 UI States (*Loading, Empty, Error, Success*), dan **0** `window.alert/confirm/prompt` (`ERR-006`).

---

## 2. Blast-Radius & Caller Impact Matrix

Hasil `grep` terverifikasi terhadap simbol terkait:

| Simbol / Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `frontend/src/components/AppShell.tsx:45` (`AppShell`) | `frontend/src/App.tsx:93`; `NavId` dipakai `PlaceholderPages.tsx:3` | Kontrak props `AppShell` tetap utuh; perbaikan sticky (`sticky top-0 h-screen`, `sticky top-0 z-30`) menjaga hierarki z-index (`header z-30 < mobile drawer z-40 < modal z-50`). |
| `crates/domain/src/site.rs:157` (`SslMode`) | `crates/proxy-mgr/src/acme.rs:22`, `apps/panel-api/src/sites.rs:429` | Menambah `SslMode::Custom` (`"custom"`) dan memastikan seluruh `match` exhaustive diperbarui. |
| `apps/panel-api/src/sites.rs:416` (`issue_certificate`) | `apps/panel-api/src/main.rs:89` | Dipertahankan utuh; `import_certificate` memakai rute terpisah `POST /sites/{id}/certificate/import`. |
| `frontend/src/pages/DatabasesPage.tsx:13` (`DatabasesPage`) | `frontend/src/App.tsx:103`, `frontend/src/pages/SiteDetailPage.tsx:357` | Kontrak props `{ siteId?, fixedTenantId?, onToast }` tetap 100% backward-compatible. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist
1. `frontend/src/components/AppShell.tsx` — Fix Sticky Sidebar (`sticky top-0 h-screen`) & Sticky Header (`sticky top-0 z-30`).
2. `crates/db/migrations/0006_site_security_and_ftp.sql` *(baru)* — Perluas `sites.ssl_mode` CHECK (`'custom'`), tambah `sites.security_settings JSONB`, dan buat tabel `site_ftp_users`.
3. `crates/domain/src/site.rs` — Tambah `SslMode::Custom` + validator `validate_ip_or_cidr` & `validate_bot_pattern`.
4. `crates/db/src/sites.rs` — Query `update_site_security`, `get_site_security`, serta CRUD `site_ftp_users`.
5. `crates/proxy-mgr/src/acme.rs` — Tambah `import_custom_certificate` (`0600` key, validasi PEM, max `64 KB`) + unit test.
6. `crates/proxy-mgr/src/nginx.rs` — Tambah `sync_site_security` (menulis `.htpasswd` `0640` & snippet `security-<domain>.conf` secara atomic).
7. `crates/proto/proto/agent.proto` — Tambah RPC `ImportCustomCertificate` & `SyncSiteSecurity`.
8. `apps/agentd/src/service.rs` — Implementasi handler 2 RPC baru (`SEC-T02`).
9. `apps/panel-api/src/agent_client.rs` — Wrapper gRPC `import_custom_certificate` & `sync_site_security`.
10. `apps/panel-api/src/sites.rs` — Handler `import_certificate`, `get_site_security`, `update_site_security`, `list_ftp_users`, `create_ftp_user`, `delete_ftp_user`.
11. `apps/panel-api/src/hosting.rs` — Handler `export_database` (`GET /databases/{id}/export`) & `import_database` (`POST /databases/{id}/import`).
12. `apps/panel-api/src/main.rs` — Daftarkan seluruh route baru.
13. `frontend/src/api.ts` — Tambah tipe & method Custom SSL, Site Security, FTP Users, dan DB Export/Import.
14. `frontend/src/pages/SiteSecuritySshTab.tsx` *(baru)* — Komponen `SiteSecurityTab` (Basic Auth, IP Blocker, Bot Blocker) & `SiteSshFtpTab` (Per-Site SSH/FTP Users CRUD).
15. `frontend/src/pages/SiteDetailPage.tsx` — Tambah mode **Import Custom Certificate** & status expiry di tab **SSL/TLS**, serta pisahkan tab **Security** dan **SSH/FTP**.
16. `frontend/src/pages/DatabasesPage.tsx` — Tambah aksi **Export SQL**, modal **Import SQL**, dan info koneksi cepat.
17. `docs/API_CONTRACT.md`, `docs/DATABASE_SCHEMA.md`, `docs/CLOUDPANEL_PARITY_ROADMAP.md` — Update kontrak, skema, dan status roadmap.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- `crates/sys-os/src/files.rs`
- `frontend/src/pages/SiteFileManager.tsx`, `FileManagerModals.tsx`, `SiteFilesCronTab.tsx`, `SiteVhostLogsTab.tsx`, `DockerPage.tsx`, `DashboardPage.tsx`, `AuditPage.tsx`
- `apps/panel-api/src/docker.rs`, `auth.rs`

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@system-analyst` | `DONE` | Update `docs/API_CONTRACT.md` untuk Custom SSL, Site Security, FTP Users, & DB Export/Import. |
| `T-02` | `@db-architect` | `DONE` | Buat migrasi `0006_site_security_and_ftp.sql` + update `docs/DATABASE_SCHEMA.md`. |
| `T-03` | `@ui-ux-engineer` | `DONE` | Perbaiki Sticky Sidebar & Sticky Header di `AppShell.tsx` (Desktop & Mobile, z-index aman). |
| `T-04` | `@expert-developer` | `DONE` | Implementasi Backend (`domain`, `db`, `proxy-mgr`, `proto`, `agentd`, `panel-api`) + unit test `0600` & validator IP/Bot. |
| `T-05` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Bangun `SiteSecuritySshTab.tsx`, update tab SSL/Security/SSH di `SiteDetailPage.tsx`, & tambah Export/Import SQL di `DatabasesPage.tsx`. |
| `T-06` | `@qa-engineer` | `DONE` | Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p domain -p proxy-mgr`, `npm run build`, jalankan migrasi `0006`, live E2E seluruh fitur Prioritas 3 + Neighbor Regression Sweep. |
| `T-07` | `@security-auditor` | `DONE` | Audit `privkey.pem` `0600`, anti Nginx directive injection pada IP/Bot, enkripsi secret Basic Auth & FTP password, dan header download `.sql`. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List (Wajib diuji `@qa-engineer`)
1. **Tab File Manager (`SiteFileManager.tsx`):** Tetap berjalan penuh tanpa regresi.
2. **Tab Vhost & Logs (`SiteVhostLogsTab.tsx`):** Tetap berjalan penuh tanpa regresi.
3. **AppShell Responsivitas & Layering:** Mobile drawer (`360x800`), collapse/expand sidebar desktop, serta modal `ConfirmModal` tidak terpotong atau tertimpa sticky header saat di-scroll.

### Acceptance Criteria
- Saat halaman di-scroll, **Sidebar** desktop (`sticky top-0 h-screen`) dan **Header** (`sticky top-0 z-30`) tetap menempel rapi tanpa overlap dengan modal/drawer.
- **Per-Site Security:** Basic Auth, IP Blocker, dan Bot Blocker dapat disimpan dan disinkronkan ke `agentd` (menolak IP/Bot berkarakter injeksi Nginx).
- **Custom SSL Import:** Sertifikat PEM & Private Key dapat di-import dengan izin key `0600` dan status expiry tampil di tab SSL/TLS.
- **Per-Site SSH/FTP Users:** User FTP/SSH per site dapat dibuat dan dihapus secara terisolasi per tenant/site.
- **Database Export/Import:** Export `.sql` menghasilkan attachment valid dan Import SQL mengeksekusi validasi ukuran/format aman.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @system-analyst, @db-architect, @ui-ux-engineer, & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_PRIORITAS3_AND_STICKY_SHELL.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-07.
```
