# 10 — Requirements Traceability Matrix (RTM)

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Mapping — Lengkapi Evidence Link Selama Implementasi  

---

## 1. Pemetaan Requirement PRD v2.1 ke Desain, Epic & Bukti Uji

| PRD Area / ID | Referensi Desain | Implementation Epic | Target Bukti Pengujian |
|---|---|---|---|
| **AUTH-001..006** | ADD §2; Security §5.1; API §1–2 | `EPIC-102` | `AUTH-T01..T08`, `SEC-T08` |
| **IAM-001..005** | ProBis §2/BP-02; Data §2; Security §5.2 | `EPIC-101`, `EPIC-102` | `SEC-T03` (IDOR), quota & permission tests |
| **AUD-001..005** | ADD §6; Data §2; Security §5.3 | `EPIC-105` | `AUD-T01`, `SEC-T07` (secret redaction) |
| **HOST-001..005** | ADD §2; API §3.2; Ops §3 | `EPIC-105` | `HOST-T01` (metrics, heartbeat, stale agent) |
| **WEB-001..010** | ProBis BP-03; ADD §4.2; Security §5.2 | `EPIC-201`, `EPIC-202` | `WEB-T01` (isolation, `nginx -t` atomicity, PHP-FPM) |
| **SSL-001..005** | ProBis BP-04; API §3.2 | `EPIC-203` | `SSL-T01` (HTTP-01 issue, renewal, key `0600`) |
| **DNS-001..003** *(v2.1)* | ProBis BP-04; Data §2; API §2/§3.2 | `EPIC-203` | `SSL-T02` (Cloudflare API, DNS-01 Wildcard SSL) |
| **DBM-001..005** | ProBis BP-05; Data §2 | `EPIC-204` | `DB-T01` (tenant scope, min privilege, rotation) |
| **FILE-001..004** | ProBis BP-03; Security §6.1/AC-04/AC-13 | `EPIC-204` | `FILE-T01`, `SEC-T04`, `SEC-T11` (privilege drop) |
| **CRON-001..003** | ProBis BP-03; Security §5.6 | `EPIC-204` | `CRON-T01`, `SEC-T06` (UID tenant, anti-injection) |
| **FW-001..004** *(v2.1)* | ProBis BP-08; ADD §5.1; Security §6.2/AC-11/14; `ADR-017` | `EPIC-205`, `EPIC-302` | `FW-T01` (anti-lockout, `sshd -t`), `SEC-T09` |
| **DCK-001..014** | ProBis BP-06; ADD §5.1; Security §6.2/AC-01/02/11 | `EPIC-301`, `EPIC-302`, `EPIC-303` | `SEC-T05`, `SEC-T09`, `DCK-T01` (Compose, terminal) |
| **CICD-001..003** *(v2.1)* | ProBis BP-09; Data §2; API §2/§3.2; Security AC-12/13 | `EPIC-304`, `EPIC-402` | `CICD-T01` (HMAC deploy, PAT scope), `SEC-T10`, `SEC-T11` |
| **BKP-001..009** | ProBis BP-07; Data §2; Ops §4 | `EPIC-401` | `BKP-T01` (SHA-256, restore drill, Panel State Backup) |
| **ALT-001..003** *(v2.1)* | ProBis BP-10; Data §2; Security §6.3/AC-12; Ops §3 | `EPIC-402` | `ALT-T01` (threshold dispatch), `SEC-T10` (SSRF guard) |
| **NFR-REL-001..006** | ADD §4.3; Data §4; API §3 | `EPIC-104` | `REL-01..REL-10` |
| **NFR-SEC-001..010** | Security §5–§7; `ADR-002/007` | `EPIC-103`, `EPIC-404` | `SEC-T01..SEC-T11` |
| **NFR-PERF-001..004** | PRD §5.1; Test §1 | `EPIC-404` | `PERF-T01` (< 80 MB idle profile), `PERF-T02` (load) |
| **NFR-OPS-001..002** *(v2.1)* | Data §5; Ops §2; `ADR-014` | `EPIC-403` | `UPG-T01` (self-update, retensi pruning) |
| **Multi-Node (Fase 5)** | ADD §5.2; Data §4; API §3.1 | `EPIC-501` | `MN-T01` (mTLS, cert rotation/revoke, PG multi-node) |
| **K8S-NET-001 & K3s (Fase 6)** | ADD §5.2; Ops RB-10; `ADR-016/018` | `EPIC-601` | `K8S-T01` (RBAC/namespace), `K8S-T02` (port 80/443) |

---

## 2. Aturan Cakupan & Status Pelacakan

- Setiap requirement **P0** wajib memiliki minimal satu acceptance test lulus sebelum rilis.
- Seluruh requirement keamanan wajib memiliki **uji positif dan uji negatif**.
- Status yang diakui: `Not started`, `In progress`, `Implemented`, `Verified`, `Accepted risk`, `Deferred`. Hanya `Verified` yang memenuhi Release Gate v1.0.
