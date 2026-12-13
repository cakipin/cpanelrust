# PLAN_20261213_SECURITY_HARDENING_100

- **Tanggal:** 2026-12-13
- **Jalur:** `FULL TRACK` (`0 → 1 → 2 → 3 → 4 → 5 → 6 → 7`)
- **Alasan Klasifikasi:** Hardening keamanan lintas crate (`domain`, `sys-os`, `templates`, `proto`, `agentd`, `panel-api`, `deploy`) + hardening konfigurasi Nginx RealIP & UFW pada VPS live `139.190.105.108`.
- **Confidence Score:** `0.98` (seluruh 6 celah keamanan/bug telah diverifikasi secara forensik pada source code & VPS live).
- **Agen Penyusun:** `@task-planner` (kolaborasi `@security-auditor` & `@qa-engineer`)
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

---

## 1. Background & Root Cause (6 Temuan Forensik)

1. **`SEC-01` (`HIGH` — Anti-Header-Spoofing & RealIP):** `crates/sys-os/src/security_suite.rs#L99-L105` langsung mempercayai `$http_cf_connecting_ip` tanpa `ngx_http_realip_module`, sehingga penyerang direct-to-origin dapat memalsukan header dan Nginx mencatat IP proxy Cloudflare (`172.70.208.52`) di `access.log`. Selain itu `panel.conf` belum meng-include `cpanelrust-waf-enforce*.conf`.
2. **`SEC-02` (`HIGH` — Anti-Self-DoS Cloudflare Proxy):** `validate_ban_ip` (`security_suite.rs#L42-L55`), `ban_ip` (`panel-api/src/security_suite.rs#L131-L141`), dan `validate_public_ban_ip` (`ai_audit.rs#L72-L89`) belum menolak 15 IPv4 + 7 IPv6 CIDR resmi Cloudflare.
3. **`SEC-03` (`MEDIUM` — Anti-Config-Injection `curl -K -`):** Validasi token di `ai_audit.rs#L412` & `cloudflare.rs#L199` belum mengunci karakter token ke `[A-Za-z0-9_-]`.
4. **`SEC-04` (`MEDIUM` — SSH Brute-Force & Vhost Hardening):** UFW port `22/tcp` masih `ALLOW IN` (belum `LIMIT IN`), `sec_scan.rs` belum mengekstrak top IP penyerang SSH, serta `crates/templates/src/lib.rs#L87-L108` belum memblokir dotfiles `location ~ /\.(?!well-known)` & eksekusi `.php` di `uploads/`.
5. **`BUG-01` (`P1`):** `apps/agentd/src/sec_scan.rs#L87-L95` hanya membaca 1 level `/var/lib/cpanelrust/agent/logs/<dir>/access.log` alih-alih 2 level `<tenant>/<domain>/nginx-access.log`; serta error autentikasi Workers AI di `ai_audit.rs#L561-L563` dikembalikan sebagai `HTTP 500`.
6. **`BUG-02` (`P2`):** Prompt di `ai_audit.rs#L244-L253` belum memiliki *baseline rubric* sehingga RAM sehat (`36%`) ditandai `MEDIUM` dan SSH key-only tetap diminta mengaktifkan public key.

---

## 2. Blast-Radius & Caller Impact Matrix

| Simbol / Kontrak | Callers Terdampak | Jaminan Kompatibilitas |
|---|---|---|
| `domain::host_sec::is_cloudflare_edge_ip` / `is_safe_public_ban_ip` / `validate_api_token_charset` | `crates/sys-os`, `apps/agentd`, `apps/panel-api` | Additive — sumber kebenaran tunggal bebas dependency eksternal. |
| `sys_os::security_suite::{validate_ban_ip, render_waf_http_conf, sync_waf_and_ips}` | `apps/agentd/src/service.rs`, unit tests `sys-os` | Signature tetap identik; menambah `00-cpanelrust-realip.conf` + atomic rollback. |
| `templates::render_nginx_vhost` | `crates/proxy-mgr`, unit tests `templates` | Additive security blocks (`deny all` dotfiles & `uploads/*.php`). |
| `proto::CollectSecuritySignalsResponse` | `apps/agentd/src/service.rs`, `apps/panel-api/src/ai_audit.rs` | Additive field #9 (`repeated SshAttackerMsg top_ssh_attackers = 9`). |
| `panel_api::security_suite::ban_ip`, `cloudflare::update_config`, `ai_audit::*` | `apps/panel-api/src/main.rs` | Kontrak URL & JSON response kompatibel 100% dengan frontend. |

---

## 3. Scope File (Whitelist vs Frozen Boundary)

### ✅ In-Scope Whitelist
1. `crates/domain/src/host_sec.rs`
2. `crates/sys-os/src/security_suite.rs`
3. `crates/templates/src/lib.rs`
4. `crates/proto/proto/agent.proto`
5. `apps/agentd/src/sec_scan.rs`
6. `apps/agentd/src/service.rs`
7. `apps/panel-api/src/security_suite.rs`
8. `apps/panel-api/src/cloudflare.rs`
9. `apps/panel-api/src/ai_audit.rs`
10. `deploy/nginx/panel.conf`
11. `docs/plans/PLAN_20261213_SECURITY_HARDENING_100.md`
12. `docs/fixes/FIX_20261213_SECURITY_HARDENING_REALIP_AI_AUDIT.md`

### ❄️ Out-of-Scope Frozen Boundary
- `apps/agentd/src/backup_mgr.rs`, `apps/panel-api/src/backup_sync.rs`, `apps/panel-api/src/file_mgr.rs`, `apps/panel-api/src/hosting.rs`, `frontend/`, serta database/file tenant live (`teswp.webmu.dev`, `tesnode.webmu.dev`, `cr_tes_tesdocker_app`).

---

## 4. Matriks Tiket WBS

| ID | Spesialis | Deskripsi | Status |
|---|---|---|---|
| **WBS-1** | `@expert-developer` | Tambah `CLOUDFLARE_IPV4_CIDRS`/`IPV6_CIDRS`, `is_cloudflare_edge_ip`, `is_safe_public_ban_ip`, `validate_api_token_charset` + unit test di `crates/domain/src/host_sec.rs`. | `DONE` |
| **WBS-2** | `@expert-developer` | Nginx RealIP (`00-cpanelrust-realip.conf`) + anti-spoofing `$remote_addr` + guard ban IP Cloudflare di `security_suite.rs`; blokir dotfiles & `uploads/*.php` di `templates/src/lib.rs` & `deploy/nginx/panel.conf`. | `DONE` |
| **WBS-3** | `@expert-developer` | Perbaiki scan log tenant 2-level (`<tenant>/<domain>/nginx-access.log`), eksklusi IP Cloudflare, dan ekstrak `top_ssh_attackers` di `agent.proto`, `sec_scan.rs`, `service.rs`. | `DONE` |
| **WBS-4** | `@expert-developer` | Terapkan guard ban IP & token charset di `panel-api/{security_suite,cloudflare,ai_audit}.rs`, ubah error auth Workers AI menjadi HTTP `400`, dan kalibrasi rubric prompt AI. | `DONE` |
| **WBS-5** | `@qa-engineer` + `@security-auditor` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run build && npm audit` (`0 error / 0 warning / 0 CVE`). | `DONE` |
| **WBS-6** | `@infra-engineer` + `@security-auditor` | Cross-compile `zigbuild`, deploy ke VPS `139.190.105.108`, terapkan `00-cpanelrust-realip.conf` + dotfile deny + `ufw limit 22/tcp`, verifikasi live 100%, catat `FIX_*.md`, commit & push. | `DONE` |

---

## 5. Neighbor Regression Test List & Acceptance Criteria
1. `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`, `/.env` = `403`, Nginx log mencatat real IP klien (bukan `172.70.*`).
2. `https://teswp.webmu.dev/` = `200`, `/.env` = `403`, `/.git/config` = `403`, `/wp-content/uploads/test-shell.php` = `403`.
3. `https://tesnode.webmu.dev/` = `200`, `/.env` = `403`, `/.git/config` = `403`, Docker `cr_tes_tesdocker_app` tetap `Up`.
4. `ufw status verbose` menunjukkan `22/tcp LIMIT IN` (v4 & v6) tanpa memutus akses SSH, dan RSS `agentd`/`panel-api` `< 15 MB`.
