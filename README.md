# RustPanel — Engineering Documentation Pack

**Paket:** Engineering Design & Delivery Documents v2.1  
**Tanggal:** 6 Desember 2026  
**Status:** Baseline Phase 0 — Sinkron dengan PRD v2.1  
**Dokumen Induk:** `PRD_RustPanel_v2.1.md`  

## 1. Tujuan Paket

Paket ini menerjemahkan kebutuhan produk dalam `PRD_RustPanel_v2.1.md` menjadi dokumen desain, keamanan, data, kontrak API/Agent, rencana implementasi, strategi pengujian, dan operasional yang siap dieksekusi oleh developer maupun *AI coding agent*.

Seluruh dokumen mempertahankan fondasi inti RustPanel: panel kontrol hosting hybrid berbasis Rust, Control Plane non-root (`panel-api`), Host Agent privileged (`agentd`) dengan Policy Gateway, Lean Monorepo 9 crate untuk v1.0 single-node, keamanan host (Firewall/SSH & anti-bypass Docker), serta jalur ekspansi multi-node dan K3s pasca-v1.0.

## 2. Daftar Dokumen

| File | Dokumen | Dipakai Untuk |
|---|---|---|
| `PRD_RustPanel_v2.1.md` | Unified Product Requirements Document | Sumber kebenaran utama fitur, NFR, keputusan terkunci, dan gate rilis. |
| `01_PROBIS.md` | Proses Bisnis & User Journey | Memahami aktor, 10 alur operasional inti (BP-01 s.d. BP-10), dan penanganan gagal. |
| `02_ARCHITECTURE_DESIGN.md` | Architecture Design Document (ADD) | Komponen sistem, Lean Monorepo 9 crate, Job Engine, dan resolusi konflik jaringan. |
| `03_SECURITY_THREAT_MODEL.md` | Security Design & Threat Model | Aset, trust boundary, STRIDE, Abuse Cases (AC-01 s.d. AC-14), dan security gate. |
| `04_DATA_ARCHITECTURE.md` | Data Architecture & Logical ERD | Entitas (termasuk Firewall, SSH, DNS, Alerting, Git Webhook), ownership, dan DB strategy. |
| `05_API_AGENT_CONTRACT.md` | API & Agent Contract Design | Acuan REST API `/api/v1`, katalog RPC Agent, job async, streaming, dan versioning. |
| `06_IMPLEMENTATION_PLAN.md` | Implementation Plan & Backlog | Pemecahan Fase 0–6, epic, dependency, DoD, dan aturan eksekusi coding agent. |
| `07_TEST_STRATEGY.md` | Test Strategy & Quality Plan | Level pengujian, katalog security `SEC-T01`–`SEC-T11`, failure tests, dan CI gates. |
| `08_DEPLOYMENT_OPERATIONS.md` | Deployment, Upgrade & Operations | Instalasi, systemd hardening, alerting, panel backup, upgrade, dan Runbook RB-01–RB-10. |
| `09_ADR_REGISTER.md` | Architecture Decision Records Register | Keputusan terkunci (`Accepted`) dan terbuka (`Proposed`/`Deferred`) ADR-001 s.d. ADR-019. |
| `10_TRACEABILITY_MATRIX.md` | Requirements Traceability Matrix | Pemetaan penuh requirement PRD v2.1 ke desain, epic, dan bukti pengujian. |

## 3. Urutan Review yang Disarankan

1. Review `PRD_RustPanel_v2.1.md` dan `01_PROBIS.md` untuk menyepakati cakupan bisnis v1.0 dan *Out-of-Scope*.
2. Review `02_ARCHITECTURE_DESIGN.md` dan `09_ADR_REGISTER.md` untuk memastikan seluruh ADR P0 sudah berstatus `Accepted`.
3. Review `03_SECURITY_THREAT_MODEL.md` sebelum menulis kode yang menyentuh OS, Docker, atau jaringan.
4. Setujui `04_DATA_ARCHITECTURE.md` dan `05_API_AGENT_CONTRACT.md` sebelum membekukan migrasi SQLx dan file `.proto`.
5. Gunakan `06_IMPLEMENTATION_PLAN.md`, `07_TEST_STRATEGY.md`, dan `10_TRACEABILITY_MATRIX.md` sebagai panduan delivery.
6. Verifikasi `08_DEPLOYMENT_OPERATIONS.md` sebelum rilis Release Candidate (v0.9).

## 4. Label Status Keputusan

- **DECIDED / Accepted:** Keputusan telah dikunci pada baseline v2.1 dan menjadi acuan implementasi langsung.
- **PROPOSED:** Rekomendasi desain; memerlukan konfirmasi owner sebelum kode terkait dibekukan.
- **TBD:** Belum ditetapkan; dilarang diasumsikan diam-diam oleh implementer.
- **DEFERRED:** Sengaja ditunda ke Fase 5/6 (pasca-v1.0).

## 5. Prinsip Implementasi Lintas Dokumen

- **No Direct OS/Docker Access in API:** `panel-api` berjalan non-root dan dilarang mengimpor crate eksekusi OS/Docker.
- **No Generic Remote Shell:** Agent hanya menerima operasi bertipe dalam allowlist (`crates/proto`).
- **Docker Anti-Bypass:** Kontainer tenant dilarang bind port ke `0.0.0.0`; wajib `127.0.0.1` atau internal network via `proxy-mgr`.
- **Privilege Drop Wajib:** Operasi File Manager dan Git Deploy di Agent wajib menurunkan hak akses ke UID/GID tenant.
- **Explicit Ownership & Idempotency:** Semua resource tenant wajib membawa `tenant_id`; semua job async wajib memakai `idempotency_key` dan state machine persisten.
- **Lean Workspace First:** Mulai dari 9 crate inti (ADR-019); jangan membuat crate kosong prematur.
