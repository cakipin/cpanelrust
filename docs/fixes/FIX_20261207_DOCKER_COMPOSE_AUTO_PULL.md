# FIX_20261207_DOCKER_COMPOSE_AUTO_PULL

- **Tanggal:** 2026-12-07
- **Severity:** P1 (Deploy Compose gagal `404: No such image` jika image belum ada di cache lokal VPS)
- **Plan:** `docs/plans/PLAN_20261207_DOCKER_COMPOSE_AUTO_PULL.md`
- **Agen:** `@expert-developer` + `@qa-engineer`
- **Status:** `DEPLOYED & VERIFIED ON VPS 139.190.105.108`

## 1. Gejala (Before)
Klik **Deploy Compose** untuk `nginx:alpine` mengembalikan error `500` dengan log:
`Docker daemon error: Docker responded with status code 404: No such image: nginx:alpine`.

## 2. Akar Masalah
[crates/docker-engine/src/client.rs](file:///Users/cakiphin/projects/CPanelRust/crates/docker-engine/src/client.rs#L166-L176) langsung memanggil `docker.create_container(...)` tanpa mengecek `inspect_image` / melakukan `create_image` (auto-pull).

## 3. Perubahan (Surgical Diff)
- `crates/docker-engine/Cargo.toml`: tambahkan `futures-util = "0.3"`.
- `crates/docker-engine/src/client.rs`: sebelum `create_container`, cek `docker.inspect_image(&svc.image)`; jika belum ada, otomatis jalankan `docker.create_image(...)` sampai selesai.

## 4. Bukti Verifikasi & Keamanan (After)
- `cargo test -p docker-engine -p agentd`: `11 passed; 0 failed` (termasuk `sec_t05_t09_rejects_unsafe_compose_and_accepts_loopback`).
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd`: 0 error, 0 warning.
- VPS `139.190.105.108`: `cpanelrust-agentd` = `active`, `cpanelrust-api` = `active`, `docker` = `active`, `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7)` — validasi Default-Deny policy (`privileged: false`, memory limit 512 MB, loopback `127.0.0.1`, anti-mount `/var/run/docker.sock`) tetap terkunci 100% sebelum pull image.
