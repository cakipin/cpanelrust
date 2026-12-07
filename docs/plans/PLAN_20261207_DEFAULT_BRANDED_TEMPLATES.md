# Action Plan & Scope: Default Branded CPanelRust Theme & Multi-Runtime Starter Templates

- **Tanggal:** 2026-12-07
- **Jalur:** `FAST TRACK`
- **Status:** `DONE` (Live QA Branded Templates PASS)

## 1. Penguncian 13 Modul Stabil (**100% FROZEN**)
Seluruh 13 modul stabil & situs aktif (`teswp.webmu.dev`, `tesnode.webmu.dev`) tetap **100% FROZEN**.

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **TPL-01** | `@expert-developer` | Buat `crates/proxy-mgr/src/branded_templates.rs` (logo resmi `include_bytes!`, `cpanelrust-theme` untuk WP, & branded Welcome HTML untuk PHP/Node/Python/Rust/Static) & hubungkan di `installer.rs`. | `DONE` |
| **TPL-02** | `@infra-engineer` + `@qa-engineer` | Test `proxy-mgr`, build Linux `agentd`, deploy ke `139.190.105.108`, & Live QA (`qa-tpl-php` & `qa-tpl-static` + clean delete). | `DONE` |
