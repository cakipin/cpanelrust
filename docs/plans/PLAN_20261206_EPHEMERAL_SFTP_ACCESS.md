# Action Plan & Scope: Real Ephemeral SFTP/SSH Access (TTL Auto-Expire)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (Live SFTP QA PASS)

## 1. Penguncian Modul Stabil (**100% FROZEN**)
1. WordPress 1-Click Installer, Update & Direct FS (`teswp.webmu.dev`, `installer.rs`, `site_installer.rs`).
2. Multi-Runtime Provisioner & Auto-Start (`Node.js`, `PHP 8.5`, `Python`, `Rust`, `Static`, `tesnode.webmu.dev`).
3. Auto-SSL Panel Custom Domain & Real Let's Encrypt SSL (`cpanelrust.webmu.dev`, `configure_panel_domain`, `acme.rs`).
4. Multi-PHP Manager (`php_mgr.rs`), Real Database Provisioning (`db_mgr.rs`).
5. UI Header Runtime & Clickable Domain (`SiteDetailPage.tsx`, `SitesPage.tsx`).
6. Auth, 2FA TOTP, Rate-Limit `429` & Security Headers (`auth.rs`, `session.rs`, `ratelimit.rs`).

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **SSH-01** | `@db-architect` | Migrasi `0009_site_ftp_expires_at.sql` + update `crates/db/src/hosting.rs` (`sites.rs`). | `DONE` |
| **SSH-02** | `@expert-developer` | Proto `ProvisionSftpUser`/`DeleteSftpUser` + `apps/agentd/src/sftp_mgr.rs` (`Match User`, `internal-sftp`, `sshd -t` + rollback). | `DONE` |
| **SSH-03** | `@expert-developer` | Wire `sites.rs` (`ttl_hours`) & `worker.rs` (auto-revoke expired SFTP users). | `DONE` |
| **SSH-04** | `@ui-ux-engineer` | Update `SiteSecuritySshTab.tsx` & `api.ts` (dropdown TTL, badge masa aktif/expired, info koneksi SFTP). | `DONE` |
| **SSH-05** | `@security-auditor` + `@qa-engineer` | Build Linux via `cargo-zigbuild`, deploy & **uji login `sftp` nyata** + uji auto-delete. | `DONE` |
