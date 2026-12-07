# PLAN: Paket 3 — Native Nginx WAF + IPS Auto-Ban + WireGuard VPN

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK` *(skema DB baru `0011_waf_ips_vpn.sql`, 2 RPC gRPC baru, engine host Nginx WAF/UFW/WireGuard, 8 endpoint API baru, 2 tab UI baru)*
- **Status:** `DONE`

---

## 1. Tujuan & Arsitektur Ringan (VPS 1 vCPU / 1 GB RAM)
1. **Native Nginx WAF (`~0 MB RAM ekstra`):** Blokir SQL Injection, XSS, LFI/Path Traversal, Bad Scanners (`sqlmap`, `nikto`, `wpscan`, `nmap`, `acunetix`), dan Rate Limit Login dengan dukungan `CF-Connecting-IP` (Cloudflare aware) + fail-safe rollback jika `nginx -t` gagal.
2. **IPS Global IP Blocklist:** Daftar IP/CIDR ter-ban (`ips_banned_ips`) yang disinkronkan secara instan ke Nginx `map` (return `403`) dan UFW (`deny`).
3. **WireGuard VPN Server (`wg0`, UDP `51820`):** Manajemen server VPN ringan (~2 MB RAM), generate keypair `0600`, alokasi subnet `10.88.0.0/24`, tambah/cabut client peer, dan unduh file konfigurasi `.conf` 1-klik.

---

## 2. In-Scope Whitelist
- `docs/plans/PLAN_20261207_WAF_IPS_AND_VPN.md`
- `crates/db/migrations/0011_waf_ips_vpn.sql`
- `crates/db/src/security.rs`, `crates/db/src/lib.rs`
- `crates/sys-os/src/security_suite.rs`, `crates/sys-os/src/lib.rs`
- `crates/templates/src/lib.rs` *(include snippet WAF optional di vhost)*
- `crates/proto/proto/agent.proto`
- `apps/agentd/src/service.rs`
- `apps/panel-api/src/agent_client.rs`, `apps/panel-api/src/security_suite.rs`, `apps/panel-api/src/main.rs`
- `frontend/src/api.ts`, `frontend/src/pages/SecuritySuiteTabs.tsx`, `frontend/src/pages/FirewallSshPage.tsx`

---

## 3. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **SEC-01** | `@db-architect` | Migrasi `0011_waf_ips_vpn.sql` & `crates/db/src/security.rs` | `DONE` |
| **SEC-02** | `@security-auditor` + `@expert-developer` | Engine `crates/sys-os/src/security_suite.rs` (Nginx WAF + IPS UFW + WireGuard `wg0`) | `DONE` |
| **SEC-03** | `@expert-developer` | RPC `SyncWafAndIps` & `ManageVpn` di `agent.proto`, `agentd`, `agent_client.rs` | `DONE` |
| **SEC-04** | `@expert-developer` | Endpoint `/api/v1/security/{waf,ips,vpn}` (`SystemAdmin` + 2FA) | `DONE` |
| **SEC-05** | `@ui-ux-engineer` | UI 4-Tab (`Host Firewall`, `SSH Public Keys`, `WAF & IPS`, `VPN WireGuard`) | `DONE` |
| **SEC-06** | `@qa-engineer` + `@infra-engineer` | Test, cross-compile, deploy VPS (`agentd` + `panel-api` + `frontend` + `wireguard-tools`), live WAF `403` test | `DONE` |
