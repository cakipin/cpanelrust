# Action Plan & Scope: Real UFW Firewall, Real SSH Keys & Tabbed UI

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (Live UFW & SSH Keys QA PASS)

## 1. Penguncian Modul Stabil (**100% FROZEN**)
1. WordPress 1-Click Installer, Update & Direct FS (`teswp.webmu.dev`).
2. Multi-Runtime Provisioner & Auto-Start (`Node.js`, `PHP 8.5`, `Python`, `Rust`, `Static`, `tesnode.webmu.dev`).
3. Auto-SSL Panel Custom Domain & Real Let's Encrypt SSL (`cpanelrust.webmu.dev`).
4. Multi-PHP Manager (`php_mgr.rs`), Real Database Provisioning (`db_mgr.rs`).
5. UI Header Runtime & Clickable Domain (`SiteDetailPage.tsx`, `SitesPage.tsx`).
6. Auth, 2FA TOTP, Rate-Limit `429` & Security Headers.
7. Real Ephemeral SFTP/SSH TTL (`sftp_mgr.rs`, `SiteSecuritySshTab.tsx`).

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **FW-01** | `@expert-developer` | Implementasi real UFW sync + managed-block `authorized_keys` sync (Anti-Lockout) di `crates/sys-os/src/firewall.rs` & wire `dry_run` di `apps/agentd/src/service.rs`. | `DONE` |
| **FW-02** | `@ui-ux-engineer` | Refactor halaman Firewall & SSH menjadi **2 Tab** (`Host Firewall` \| `SSH Public Keys`) dengan counter badge. | `DONE` |
| **FW-03** | `@security-auditor` + `@qa-engineer` | Build Linux `agentd` via `cargo-zigbuild`, deploy & uji live UFW + `authorized_keys` di `139.190.105.108`. | `DONE` |
