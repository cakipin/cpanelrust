# 09 — Architecture Decision Records (ADR) Register

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0 — ADR P0 Utama Terkunci (`Accepted`)  

---

## 1. Decision Register (`ADR-001` – `ADR-019`)

| ADR | Topik | Prioritas | Keputusan / Rekomendasi Baseline v2.1 | Status |
|---|---|---|---|---|
| **ADR-001** | Database Strategy (SQLite vs PostgreSQL) | P0 | **PostgreSQL** dikunci untuk state panel v1.0 dan seterusnya (dipasang lokal via paket OS, role hak minimum). SQLite **ditolak** agar tidak ada dua jalur uji dan tidak perlu migrasi engine di Fase 5. | **Accepted (Revisi 2026-12-06)** |
| **ADR-002** | Local Agent Identity | P0 | Unix Domain Socket (`/run/rustpanel/agentd.sock`, mode `0660`) + verifikasi kernel `SO_PEERCRED` untuk UID `rustpanel`. | **Accepted** |
| **ADR-003** | Agent Operation Authorization | P0 | Typed RPC allowlist (`crates/proto`) + Agent Security Gateway + validasi scope host/tenant & proteksi replay. | **Accepted** |
| **ADR-004** | Tenant Account & Resource Model | P0 | Setiap resource tenant memiliki tepat satu `tenant_id` pemilik; hierarki reseller mendalam ditunda pasca-v1.0. | **Accepted** |
| **ADR-005** | Web Hosting & Filesystem Isolation | P0 | Dedicated UID/GID, PHP-FPM pool terpisah, `cgroup v2` (`systemd` slice), serta **wajib privilege drop** di Agent saat menyentuh file tenant. | **Accepted** |
| **ADR-006** | Docker Security Policy | P0 | Docker socket eksklusif Agent (`bollard`); default-deny `privileged`, host namespace, device, extra caps, dan arbitrary bind mount. | **Accepted** |
| **ADR-007** | Secrets Encryption & Key Management | P0 | Envelope encryption **AES-256-GCM** dengan *master key* terpisah di luar file database (`0600`) + rotasi terkontrol. | **Accepted** |
| **ADR-008** | Default Reverse Proxy Engine | P1 | **Nginx** sebagai default instalasi v1.0 (ekosistem hosting matang), dengan arsitektur adapter `proxy-mgr` yang mendukung Caddy. | **Accepted** |
| **ADR-009** | Configuration Template Engine | P1 | **MiniJinja** dipilih sebagai template engine tunggal yang ringan dan deterministik. | **Accepted** |
| **ADR-010** | Job Persistence & Queue | P0 | Persisted job state machine di state store + worker internal modular monolith dengan `idempotency_key` dan `lock_key`. | **Accepted** |
| **ADR-011** | Desired vs Actual State Reconciliation | P0 | Pisahkan `desired_state` dari `actual_state_snapshot`; gunakan compensating action dan reconciliation loop. | **Accepted** |
| **ADR-012** | API-Agent Protocol Versioning | P0 | Versioned gRPC contract; Agent mengumumkan min/max protocol version dan API menolak mismatch sebelum operasi write. | **Accepted** |
| **ADR-013** | Audit Retention & Immutability | P1 | Append-only di lapisan aplikasi; retensi default 365 hari dengan fitur ekspor terfilter (CSV/JSON). | **Proposed** |
| **ADR-014** | Installer & Self-Update Artifact Trust | P0 | Verifikasi checksum + cryptographic signature, pre-migration Panel State Backup, dan atomic binary swap. | **Accepted** |
| **ADR-015** | Backup Consistency, Verification & RPO/RTO | P0 | Manifest + SHA-256 wajib; consistent DB dump; status `verified` hanya setelah integritas lolos; target RPO/RTO default ditetapkan sebelum v0.9. | **Proposed** |
| **ADR-016** | Kubernetes Control Boundary | Deferred | Control Plane kelola desired workload/policy via `kube-rs` (RBAC terbatas); Agent hanya kelola lifecycle node K3s. | **Deferred (Fase 6)** |
| **ADR-017** *(Baru v2.1)* | Host Firewall & Docker `iptables` Anti-Bypass | P0 | Manajemen `nftables`/`ufw` dengan Anti-Lockout Safeguard; kontainer wajib bind `127.0.0.1`/internal network dan diekspos hanya via `proxy-mgr`. | **Accepted** |
| **ADR-018** *(Baru v2.1)* | Resolusi Konflik Port 80/443 K3s | P1 | Bootstrap K3s pada node hybrid wajib memakai `--disable=traefik` agar `proxy-mgr` memegang port 80/443, atau pisahkan sebagai Dedicated K3s Node. | **Accepted (Fase 6)** |
| **ADR-019** *(Baru v2.1)* | Strategi Lean Monorepo v1.0 | P0 | Mulai dengan **9 crate inti** + 3 binary apps; pemecahan crate tambahan hanya dilakukan saat batas kompleksitas nyata tercapai. | **Accepted** |

---

## 2. Template ADR Baru

```markdown
# ADR-NNN — Judul Keputusan
- Status: Proposed | Accepted | Rejected | Superseded | Deferred
- Date: YYYY-MM-DD
- Owners: ...
- Related Requirements: ...

## Context
## Options Considered
## Decision
## Consequences & Security Implications
## Validation Plan
```

---

## 3. Aturan Change Control

Setiap perubahan pada privilege Agent, penambahan RPC, skema enkripsi, aturan firewall/Docker anti-bypass, atau strategi database wajib melalui revisi ADR dan persetujuan owner keamanan sebelum digabungkan ke branch utama.
