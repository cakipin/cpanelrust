# Action Plan & Scope: Per-Site OS User Isolation, Dedicated PHP-FPM Pool & SFTP Chroot Jail

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` (Adversarial Live QA PASS)

## 1. Penguncian 9 Modul Stabil (**100% FROZEN**)
Seluruh 9 modul stabil (`WordPress Core/Update/FS`, `Multi-Runtime`, `Auto-SSL Panel`, `Multi-PHP`, `Database`, `UI Header Runtime`, `Auth/2FA/RateLimit`, `Ephemeral SFTP TTL`, `Real UFW & SSH Keys 2-Tab`) serta situs aktif `teswp.webmu.dev` dan `tesnode.webmu.dev` **100% FROZEN**.

## 2. Work Breakdown Structure (WBS)
| Tiket | Agen | Deskripsi | Status |
| :-: | :--- | :--- | :-: |
| **ISO-01** | `@expert-developer` | Per-Site OS User (`site_<hash>`) + Dedicated PHP-FPM Pool (`/etc/php/<ver>/fpm/pool.d/site-<domain>.conf`, `open_basedir`) + clean delete + Nginx reload pada `sync_site_security`. | `DONE` |
| **ISO-02** | `@expert-developer` | Upgrade `apps/agentd/src/sftp_mgr.rs` dengan **`ChrootDirectory`** (`root:root 0755`) + `ForceCommand internal-sftp -d /public`. | `DONE` |
| **ISO-03** | `@security-auditor` + `@qa-engineer` | Build Linux `agentd`, deploy ke `139.190.105.108`, & **Adversarial Live QA** (cross-site PHP read blocked + SFTP chroot `/etc/passwd` blocked + clean delete). | `DONE` |
