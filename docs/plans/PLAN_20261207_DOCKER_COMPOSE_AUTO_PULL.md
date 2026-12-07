# PLAN_20261207_DOCKER_COMPOSE_AUTO_PULL

- **Tanggal:** 2026-12-07
- **Track:** `FAST TRACK` (2 file in-scope)
- **Agen:** `@task-planner` → `@expert-developer` → `@qa-engineer`
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

## 1. Akar Masalah
Saat pengguna menjalankan **Deploy Compose** (misal `nginx:alpine`), `DockerManager::deploy_compose` di `crates/docker-engine/src/client.rs` langsung memanggil `docker.create_container(...)` tanpa mengecek/menarik image terlebih dahulu (`create_image`), sehingga Docker daemon membalas `404: No such image: nginx:alpine`.

## 2. Scope File (In-Scope)
1. `crates/docker-engine/Cargo.toml` — tambahkan `futures-util = "0.3"` (sudah ada di lockfile).
2. `crates/docker-engine/src/client.rs` — cek `docker.inspect_image(&svc.image)`, jika belum ada jalankan `docker.create_image(...)` sampai selesai sebelum `create_container`.

## 3. Verifikasi
- `cargo test -p docker-engine -p agentd` ➔ 0 error.
- `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39 -p agentd` ➔ 0 error.
- Deploy `agentd` ke VPS `139.190.105.108`, restart `cpanelrust-agentd` + `cpanelrust-api`, cek `systemctl is-active` & `/healthz`.
