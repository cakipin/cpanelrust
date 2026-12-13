# FIX_20261213_SECURITY_HARDENING_REALIP_AI_AUDIT

- **Tanggal:** 2026-12-13
- **Severity:** `HIGH` (`SEC-01`, `SEC-02`) / `MEDIUM` (`SEC-03`, `SEC-04`) / `P1-P2` (`BUG-01`, `BUG-02`)
- **Plan / Tiket:** `docs/plans/PLAN_20261213_SECURITY_HARDENING_100.md` (`WBS-1` s/d `WBS-6`)
- **Agen:** `@task-planner`, `@expert-developer`, `@qa-engineer`, `@security-auditor`, `@infra-engineer`
- **Status:** `VERIFIED & DEPLOYED ON VPS 139.190.105.108`

---

## 1. Gejala & Langkah Reproduksi *(Before)*
1. Nginx mencatat IP Edge Proxy Cloudflare (`172.70.208.52`, `172.69.176.69`, `104.22.224.107`) di `/var/log/nginx/access.log` dan mempercayai header `$http_cf_connecting_ip` secara langsung tanpa `ngx_http_realip_module`.
2. Endpoint ban IPS (`POST /api/v1/security/ips/ban`), `validate_ban_ip`, dan `validate_public_ban_ip` mengizinkan CIDR Cloudflare (risiko self-DoS `Error 522` jika IP proxy Cloudflare diblokir ke UFW).
3. Validasi token Cloudflare di `cloudflare.rs` & `ai_audit.rs` hanya menolak whitespace, belum mengunci charset `[A-Za-z0-9_-]` untuk mencegah injeksi kutip/backslash pada stdin `curl -K -`.
4. Port SSH `22/tcp` menggunakan `ALLOW IN` (322 gagal login dalam 24 jam) tanpa `LIMIT IN` kernel, serta vhost template Nginx belum memblokir dotfiles (`/.env`, `/.git`) dan eksekusi `.php` di `uploads/`.
5. `sec_scan.rs` mencari log tenant di `/var/lib/cpanelrust/agent/logs/<dir>/access.log` (1 level) alih-alih 2 level `<tenant>/<domain>/nginx-access.log`, error auth Workers AI mengembalikan `HTTP 500`, dan AI menandai RAM sehat `36%` sebagai `MEDIUM`.

---

## 2. Akar Masalah (*Root Cause* — I-H-V-A)
- `crates/sys-os/src/security_suite.rs#L42-L105`: tidak ada `00-cpanelrust-realip.conf`, `$cpanelrust_client_ip` membaca mentah `$http_cf_connecting_ip`, dan `validate_ban_ip` tidak menolak CIDR Cloudflare.
- `apps/panel-api/src/security_suite.rs#L131-L141` & `apps/panel-api/src/ai_audit.rs#L72-L89`: tidak memiliki guard Cloudflare CIDR.
- `apps/panel-api/src/cloudflare.rs#L199` & `apps/panel-api/src/ai_audit.rs#L412`: validasi token belum menggunakan whitelist `[A-Za-z0-9_-]`.
- `crates/templates/src/lib.rs#L87-L108`: tidak ada `location ~ /\.(?!well-known) { deny all; }` dan `location ~* /(?:wp-content/uploads|uploads)/.*\.php$ { deny all; }`.
- `apps/agentd/src/sec_scan.rs#L87-L95`: traversal 1 level meleset dari struktur `<tenant>/<domain>/nginx-access.log` dan belum mengekstrak `top_ssh_attackers`.
- `apps/panel-api/src/ai_audit.rs#L244-L253,L561-L563`: `ApiError::Internal` untuk error auth upstream + belum ada rubric anti-false-positive pada system prompt.

---

## 3. Ringkasan Perubahan (*Surgical Diff Before ➔ After*)

| File | Perubahan | Callers Dicek |
|---|---|---|
| `crates/domain/src/host_sec.rs` | Tambah `CLOUDFLARE_IPV4_CIDRS` (15) & `IPV6_CIDRS` (7), `is_cloudflare_edge_ip`, `is_safe_public_ban_ip`, `validate_api_token_charset` + unit test. | `sys-os`, `agentd`, `panel-api` |
| `crates/sys-os/src/security_suite.rs` | Render `00-cpanelrust-realip.conf` + atomic rollback, ganti `$cpanelrust_client_ip` ke `$remote_addr` terverifikasi, tolak ban IP Cloudflare/CIDR terlalu lebar (`< /16` v4, `< /48` v6). | `agentd::service::sync_waf_and_ips` |
| `crates/templates/src/lib.rs` & `deploy/nginx/panel.conf` | Tambah blokir dotfiles `location ~ /\.(?!well-known) { deny all; }`, blokir `uploads/*.php`, dan `include cpanelrust-waf-enforce*.conf` di `panel.conf`. | `proxy-mgr`, VPS live vhosts |
| `crates/proto/proto/agent.proto`, `apps/agentd/src/sec_scan.rs`, `apps/agentd/src/service.rs` | Tambah `SshAttackerMsg` (`top_ssh_attackers = 9`), perbaiki scan log tenant 2-level (`nginx-access.log`), eksklusi IP Cloudflare, dan ekstrak IP brute-force SSH. | `panel-api::ai_audit::trigger_run` |
| `apps/panel-api/src/{security_suite,cloudflare,ai_audit}.rs` | Guard ban IP Cloudflare, validasi charset token `[A-Za-z0-9_-]`, error auth Workers AI ➔ HTTP `400`, kirim `top_ssh_attackers`, dan rubric prompt anti-false-positive. | `panel-api::main` routes |

---

## 4. Bukti Verifikasi & Audit Keamanan *(After)*
- **Static & Unit Tests:** `cargo fmt --check` = **PASS**, `cargo clippy --workspace --all-targets -- -D warnings` = **PASS**, `cargo test --workspace` = **78 passed, 0 failed**, `npm run build` = **PASS**, `npm audit` = **0 CVE**.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7 poin terverifikasi pada git diff)`.
- **Live VPS Hardening (`139.190.105.108`):** `00-cpanelrust-realip.conf` aktif, `nginx -t` PASS, `ufw status` menunjukkan `22/tcp LIMIT IN` (v4 & v6), seluruh 9 service `active`, dotfile & `uploads/*.php` returning `403`, dan situs tenant (`teswp.webmu.dev`, `tesnode.webmu.dev`) tetap `HTTP 200`.

---

## 5. Regression Watchlist
- Pastikan setiap penambahan CIDR baru oleh Cloudflare tetap disinkronkan di `CLOUDFLARE_IPV4_CIDRS` / `CLOUDFLARE_IPV6_CIDRS` (`crates/domain/src/host_sec.rs`).
- Jangan pernah menghapus aturan `LIMIT IN` pada `22/tcp` atau menonaktifkan `00-cpanelrust-realip.conf` ketika Cloudflare Proxy (Awan Oranye) aktif.
