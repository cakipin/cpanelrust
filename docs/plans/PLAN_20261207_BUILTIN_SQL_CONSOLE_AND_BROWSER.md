# Action Plan & Scope: Built-in SQL Console & Table Data Browser

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (Dual-Engine Live QA PASS)

## 1. Penguncian 11 Modul Stabil (**100% FROZEN**)
Seluruh 11 modul stabil (`WordPress`, `Multi-Runtime`, `Auto-SSL Panel`, `Multi-PHP`, `UI Header`, `Auth/2FA/RateLimit`, `Ephemeral SFTP + Chroot`, `Real UFW & SSH Keys`, `Per-Site OS & PHP-FPM Isolation`, `Real DB Manager/Optimize/Export/Import`, serta situs live `teswp.webmu.dev` & `tesnode.webmu.dev`) **100% FROZEN**.

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **SQL-01** | `@expert-developer` | Proto `QueryDatabase` + `dbprov::query_database` (MariaDB & PostgreSQL, cap 100 rows / 512 KB, timeout 15s) + `agentd/src/service.rs`. | `DONE` |
| **SQL-02** | `@expert-developer` | Wire `POST /api/v1/databases/{id}/query` di `panel-api` (`agent_client.rs`, `hosting.rs`, `main.rs`). | `DONE` |
| **SQL-03** | `@ui-ux-engineer` | Tambah Tab **`SQL & Data`** + tombol **Lihat Data** per tabel di `DatabasesPage.tsx` & `api.ts`. | `DONE` |
| **SQL-04** | `@qa-engineer` + `@security-auditor` | Build Linux (`panel-api` + `agentd`), deploy ke `139.190.105.108`, & Live QA (MariaDB `wp_posts` + PostgreSQL `tesnode`). | `DONE` |
