# Action Plan & Scope: UI Header Runtime & Clickable Domain

- **Tanggal:** 2026-12-06
- **Jalur:** `FAST TRACK`
- **Status:** `DONE` (**HARD STOP di Staging — Guardrail 1**)
- **Kebijakan Lock:** Seluruh backend Rust & logika WordPress tetap **100% FROZEN**.

## 1. Scope Lock
- **In-Scope Whitelist (3 File):**
  1. `frontend/src/pages/SiteDetailPage.tsx` — Layout header proporsional (`flex-wrap`), badge runtime 1 baris (`whitespace-nowrap`), label `HTTPS (SSL)`, dan domain clickable link dengan ikon `ExternalLink`.
  2. `frontend/src/pages/SitesPage.tsx` — Domain clickable link pada kartu daftar site.
  3. `docs/plans/PLAN_20261206_UI_HEADER_RUNTIME_DOMAIN_LINK.md` — Dokumen plan ini.
- **Out-of-Scope:** Seluruh `apps/*`, `crates/*`, komponen shared `StatusBadge`, dan logika WordPress.

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **UI-01** | `@ui-ux-engineer` | Rapikan layout header `SiteDetailPage.tsx` & jadikan domain clickable di `SiteDetailPage.tsx` + `SitesPage.tsx`. | `DONE` |
| **UI-02** | `@infra-engineer` + `@qa-engineer` | Build `frontend/dist`, deploy ke Staging `139.190.105.108`, verifikasi live (**HARD STOP di Staging**). | `DONE` |
