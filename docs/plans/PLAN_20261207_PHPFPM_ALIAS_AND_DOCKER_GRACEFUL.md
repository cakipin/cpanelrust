# PLAN: PHP-FPM Unit Auto-Detection & Graceful Docker Unavailable State

- **Tanggal:** 2026-12-07
- **Jalur:** `FAST TRACK` *(2 file Rust: `apps/agentd/src/service.rs`, `apps/panel-api/src/docker.rs` — zero DB/UI breaking changes)*
- **Status:** `DONE`

---

## 1. Root Cause
1. `agentd` (`list_services` & `restart_service`) menggunakan nama unit generik `php-fpm`, padahal di Ubuntu unit aktifnya adalah `php8.5-fpm` (versi spesifik), sehingga status muncul `inactive` dan tombol Restart gagal (`Unit php-fpm.service not found`).
2. Di VPS tanpa Docker daemon (`/var/run/docker.sock` tidak ada), `GET /api/v1/docker/containers` mengembalikan `500 Internal` dan memenuhi log `panel-api` dengan `Docker daemon error: Socket not found`.

## 2. In-Scope Whitelist
- `docs/plans/PLAN_20261207_PHPFPM_ALIAS_AND_DOCKER_GRACEFUL.md`
- `apps/agentd/src/service.rs`
- `apps/panel-api/src/docker.rs`

## 3. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **QAFIX-01** | `@expert-developer` | Deteksi otomatis unit `php*-fpm` aktif untuk alias `php-fpm` di `list_services` & `restart_service` (`apps/agentd/src/service.rs`) | `DONE` |
| **QAFIX-02** | `@expert-developer` | Kembalikan `200 OK` `{ items: [], docker_available: false }` bila `/var/run/docker.sock` tidak tersedia di `apps/panel-api/src/docker.rs` | `DONE` |
| **QAFIX-03** | `@qa-engineer` + `@infra-engineer` | Test, cross-compile `agentd` & `panel-api`, deploy ke VPS, restart keduanya, verifikasi live 0 error | `DONE` |
