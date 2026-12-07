# Action Plan & Scope: Pagination 50 Tabel & Quick SQL Templates (WP Recovery / Add Table)

- **Tanggal:** 2026-12-07
- **Jalur:** `FAST TRACK`
- **Status:** `DONE` (Live di `https://cpanelrust.webmu.dev/`)

## 1. Penguncian 12 Modul Stabil (**100% FROZEN**)
Seluruh backend Rust (`apps/*`, `crates/*`) dan 12 modul stabil tetap **100% FROZEN**.

## 2. Scope Lock
- **In-Scope Whitelist (2 File):**
  1. `frontend/src/pages/DatabasesPage.tsx` — Pagination 50 tabel/halaman + cari tabel, pagination 50 baris saat browse data, & dropdown `Quick SQL Templates` (Buat Tabel Baru, Reset Password Admin WP, Tambah Admin WP Baru, Ubah URL Situs WP, Daftar User WP).
  2. `docs/plans/PLAN_20261207_DB_PAGINATION_AND_SQL_TEMPLATES.md`.

## 3. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **DBUI-01** | `@ui-ux-engineer` | Tambah pagination 50 tabel + cari tabel + pagination 50 baris + `Quick SQL Templates` di `DatabasesPage.tsx`. | `DONE` |
| **DBUI-02** | `@infra-engineer` + `@qa-engineer` | Build `frontend/dist`, Vitest, deploy ke `139.190.105.108`, verifikasi live `https://cpanelrust.webmu.dev/`. | `DONE` |
