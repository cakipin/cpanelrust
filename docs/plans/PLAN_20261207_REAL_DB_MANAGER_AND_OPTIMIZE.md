# Action Plan & Scope: Real Database Manager, Optimize DB & Fix Add DB

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (Live End-to-End DB Manager QA PASS)

## 1. Penguncian 10 Modul Stabil (**100% FROZEN**)
Seluruh 10 modul stabil (`WordPress Core/Update/FS`, `Multi-Runtime`, `Auto-SSL Panel`, `Multi-PHP`, `UI Header`, `Auth/2FA`, `Ephemeral SFTP + Chroot`, `Real UFW & SSH Keys`, `Per-Site OS & PHP-FPM Isolation`) tetap **100% FROZEN**.

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **DB-01** | `@expert-developer` | Proto + `agentd/src/dbprov.rs` & `service.rs`: `InspectDatabase`, `OptimizeDatabase`, `ExportDatabase` (`mysqldump`/`pg_dump`), `ImportDatabase`, `ChangeDatabasePassword`. | `DONE` |
| **DB-02** | `@expert-developer` | Wire `panel-api` (`agent_client.rs`, `hosting.rs`, `main.rs`) untuk 5 operasi riil & validasi `create_database`. | `DONE` |
| **DB-03** | `@ui-ux-engineer` | Upgrade `DatabasesPage.tsx` & `api.ts` (perbaikan form Add DB + tampilan **Manage DB** 4 tab: Tables & Size, Optimize, Export/Import SQL, Kredensial & Password). | `DONE` |
| **DB-04** | `@security-auditor` + `@qa-engineer` | Build Linux (`panel-api` + `agentd`), deploy ke `139.190.105.108`, & Live QA End-to-End (Create ➔ Import ➔ Inspect ➔ Optimize ➔ Real Export ➔ Password ➔ Delete). | `DONE` |
