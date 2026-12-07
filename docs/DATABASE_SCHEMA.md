# Database Schema — CPanelRust (Batch 1)

Engine: **PostgreSQL 16+** via **SQLx** (`crates/db`).
Migrasi aktif: `crates/db/migrations/0001_init.sql`.

## Tabel Batch 1 (EPIC-101 & EPIC-102)
- `tenants`: `id (UUID PK)`, `name (UNIQUE)`, `status (active|suspended|deleted)`, `linux_uid (>= 10000)`, `linux_gid (>= 10000)`, `created_at`.
- `users`: `id (UUID PK)`, `username (lowercase UNIQUE)`, `email`, `password_hash (Argon2id)`, `status (active|locked|disabled)`, `failed_logins`, `locked_until`, `created_at`.
- `user_roles`: `user_id (PK, FK users)`, `role (system_admin|reseller|tenant_admin|tenant_member)`, `tenant_id (FK tenants)`. Constraint: `system_admin` wajib `tenant_id IS NULL`; peran lain wajib `tenant_id IS NOT NULL`.
- `secrets`: `id (UUID PK)`, `tenant_id`, `purpose`, `ciphertext (BYTEA)`, `nonce (12 byte)`, `key_version`, `rotated_at`, `revoked_at`, `created_at`. Enkripsi AES-256-GCM dengan AAD `purpose|tenant_id`.
- `mfa_factors`: `id (UUID PK)`, `user_id (FK users)`, `type ('totp')`, `secret_id (FK secrets)`, `enabled_at`, `last_used_step (anti-replay)`, `created_at`.
- `sessions`: `id (UUID PK)`, `user_id (FK users)`, `token_hash (32B SHA-256 UNIQUE)`, `csrf_hash (32B)`, `mfa_verified`, `expires_at`, `revoked_at`, `created_at`.
- `audit_events`: `id (IDENTITY PK)`, `occurred_at`, `actor_id`, `tenant_id`, `action`, `target_type`, `target_id`, `outcome (success|failure|denied)`, `correlation_id`, `metadata (JSONB)`. Dilindungi trigger `audit_events_immutable` (menolak `UPDATE`, `DELETE`, `TRUNCATE`).

## Tabel Batch 2 (EPIC-103..105 — `0002_jobs_and_hosts.sql`)
- `hosts`: `id (UUID PK)`, `display_name (UNIQUE)`, `status (active|offline|maintenance)`, `agent_version`, `last_seen_at`, `created_at`.
- `jobs`: `id (UUID PK)`, `tenant_id`, `actor_id`, `host_id`, `operation_type`, `resource_type`, `resource_id`, `idempotency_key (UNIQUE)`, `lock_key`, `status (queued|running|retry_wait|succeeded|failed|needs_reconciliation)`, `attempt_count`, `max_attempts`, `payload`, `last_error`, `correlation_id`, `deadline_at`, `created_at`, `updated_at`.
- `job_attempts`: `id (IDENTITY PK)`, `job_id (FK jobs)`, `attempt_no`, `status`, `error_msg`, `started_at`, `finished_at`.
- `resource_locks`: `lock_key (PK)`, `job_id (FK jobs)`, `acquired_at`, `expires_at`.

## Tabel Batch 3 (EPIC-201..203 — `0003_web_hosting.sql`)
- `dns_providers`: `id (UUID PK)`, `tenant_id`, `provider_type ('cloudflare')`, `name`, `credential_secret_id (FK secrets)`, `status`, `created_at`.
- `sites`: `id (UUID PK)`, `tenant_id (FK tenants RESTRICT)`, `domain (UNIQUE)`, `doc_root`, `runtime_type (static|php|proxy)`, `php_version`, `proxy_port`, `ssl_mode (none|http01|dns01_wildcard)`, `dns_provider_id`, `ssl_expires_at`, `php_settings (JSONB)`, `status (provisioning|active|error|deleting)`, `created_at`, `updated_at`.

## Tabel Batch 4 (EPIC-204..205 — `0004_batch4_hosting_hostsec.sql`)
- `database_resources`: `id (UUID PK)`, `tenant_id`, `site_id`, `engine (postgresql|mariadb)`, `db_name (UNIQUE)`, `db_user`, `secret_id (FK secrets)`, `status`, `created_at`.
- `cron_jobs`: `id (UUID PK)`, `tenant_id`, `site_id`, `schedule`, `command`, `enabled`, `created_at`.
- `firewall_rules`: `id (UUID PK)`, `direction`, `action (allow|deny)`, `protocol (tcp|udp)`, `port`, `source_cidr`, `comment`, `is_protected` (seed port 22, 80, 443, 8080 = `TRUE`), `created_at`.
- `ssh_keys`: `id (UUID PK)`, `label`, `public_key`, `fingerprint (UNIQUE)`, `created_at`.

## Tabel Batch 5 (EPIC-301..302 — `0005_docker_projects.sql`)
- `registry_credentials`: `id (UUID PK)`, `tenant_id`, `name`, `registry_url`, `username`, `secret_id (FK secrets)`, `created_at`.
- `container_projects`: `id (UUID PK)`, `tenant_id (FK tenants RESTRICT)`, `project_name`, `compose_yaml`, `internal_network`, `status (validated|deployed|stopped|error)`, `created_at`, `updated_at`, `UNIQUE(tenant_id, project_name)`.

## Role Aplikasi (`crates/db/scripts/setup_app_role.sql`)
- `rustpanel_app`: `NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT`.
- Hanya `SELECT, INSERT, UPDATE, DELETE` pada tabel operasional (termasuk `hosts`, `jobs`, `job_attempts`, `resource_locks`), serta **`SELECT, INSERT` saja** pada `audit_events` (tanpa DDL dan tanpa hak ubah/hapus audit).

## Migrasi 0006 — Site Security & Per-Site SSH/FTP (`0006_site_security_and_ftp.sql`)
- `sites.ssl_mode`: diperluas mendukung `'custom'` (selain `'none'`, `'http01'`, `'dns01_wildcard'`).
- `sites.security_settings`: `JSONB NOT NULL DEFAULT '{}'::jsonb` menyimpan konfigurasi non-rahasia (`basic_auth_enabled`, `basic_auth_user`, `has_basic_auth_password`, `blocked_ips`, `blocked_bots`).
- `site_ftp_users`: `(id, tenant_id, site_id, username UNIQUE, home_subpath, secret_id -> secrets(id), created_at)` dengan indeks `site_ftp_users_site_idx (site_id, created_at DESC)`.

## Migrasi 0007 — Instance Settings & Automated Backups (`0007_backups_and_instance.sql`)
- `instance_settings`: `(key PRIMARY KEY, value, updated_at)` untuk `timezone` & `panel_domain`.
- `backup_targets`: `(id, name UNIQUE, target_type CHECK ('local'|'s3'|'sftp'), endpoint, retention_days 1..365, schedule_cron, secret_id -> secrets(id), created_at)`.
- `backup_runs`: `(id, target_id -> backup_targets(id) ON DELETE CASCADE, status, size_bytes, sha256_manifest, notes, created_at)` dengan indeks `backup_runs_created_idx`.

## Migrasi 0008 — Alert Channels & Scoped API Tokens (`0008_alerts_and_tokens.sql`)
- `alert_channels`: `(id, name UNIQUE, channel_type CHECK ('webhook'|'discord'|'slack'|'telegram'), secret_id -> secrets(id), enabled, created_at)`.
- `api_tokens`: `(id, user_id -> users(id) ON DELETE CASCADE, name, token_prefix, token_hash UNIQUE, scopes TEXT[], expires_at, created_at)` dengan indeks `api_tokens_user_idx`.

## Migrasi 0009 — Multi-Runtime Support (`0009_multi_runtime.sql`)
- `sites.runtime_type`: CHECK constraint diperluas mendukung `'static'`, `'php'`, `'wordpress'`, `'nodejs'`, `'rust'`, `'python'`, `'proxy'`.
