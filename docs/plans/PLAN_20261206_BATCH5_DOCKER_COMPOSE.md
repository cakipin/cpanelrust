# PLAN — Batch 5: Docker Engine & Compose Anti-Bypass (`EPIC-301..302`)

- **Jalur:** `FULL TRACK`
- **Status:** `DONE`

## Scope Lock
- **In-Scope:** `crates/domain/src/docker.rs`, `crates/docker-engine/`, `crates/proto/proto/agent.proto`, `apps/agentd/src/service.rs`, `crates/db/migrations/0005_docker_projects.sql`, `crates/db/src/docker.rs`, `crates/db/tests/docker_db.rs`, `apps/panel-api/src/docker.rs`, `frontend/src/pages/DockerPage.tsx`, `docs/`.
- **Out-of-Scope:** `auth.rs`, `session.rs`, `sites.rs`, `hosting.rs`, `proxy-mgr/`, `sys-os/`, Batch 6 (`logs/terminal/git-webhook`).

## WBS
| # | Spesialis | Tugas | Status |
|---|---|---|---|
| 1 | `@db-architect` | Migrasi `0005`, `setup_app_role.sql`, `crates/db/src/docker.rs`, `docker_db.rs` | `DONE` |
| 2 | `@expert-developer` | `domain/docker.rs`, `docker-engine` (`bollard` + policy), RPC `agentd` & `panel-api` | `DONE` |
| 3 | `@ui-ux-engineer` | `DockerPage.tsx` (Compose + Policy Check, Containers, Registries) | `DONE` |
| 4 | `@qa-engineer` | `fmt`, `clippy`, `test`, Neighbor Sweep, `/chrome-devtools` `360x800` & `1440x900` | `DONE` |
| 5 | `@security-auditor` | Boundary check (`panel-api` bebas `bollard`), `SEC-T05`, `SEC-T09`, 0 secret leak | `DONE` |
