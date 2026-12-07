# 04 — Data Architecture & Logical ERD

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0 — Database Default v1.0 Terkunci (ADR-001)  

---

## 1. Prinsip Data

1. **Tenant Ownership Eksplisit:** Semua entitas milik tenant wajib memiliki `tenant_id` yang ditegakkan di lapisan repository dan constraint database.
2. **Desired vs Actual State:** Konfigurasi target (`desired_state`) dipisahkan dari hasil observasi aktual host (`actual_state_snapshot`).
3. **Transaksi Singkat:** Operasi eksternal (Agent RPC, Docker, ACME, S3) dilarang berada di dalam transaksi database terbuka.
4. **Secrets Separation:** Nilai rahasia disimpan sebagai ciphertext **AES-256-GCM** (`secrets`), terpisah dari *master key* di sistem file (`0600`).
5. **Satu Jalur Migrasi Bersih:** Abstraksi SQLx menjaga kompatibilitas skema dan satu engine **PostgreSQL** untuk single-node v1.0 maupun multi-node (Fase 5); tidak ada jalur SQLite.

---

## 2. Entitas Logis Lengkap (v2.1)

| Entitas | Field Konseptual Utama | Ownership |
|---|---|---|
| `User` | `id`, `username`, `email`, `password_hash`, `status`, `created_at` | Global |
| `Session` | `id`, `user_id`, `token_hash`, `expires_at`, `revoked_at` | User |
| `MfaFactor` | `id`, `user_id`, `type`, `secret_ref`, `enabled_at` | User |
| `ApiCredential` (PAT) | `id`, `user_id`, `tenant_id?`, `name`, `token_hash`, `scopes_json`, `expires_at`, `revoked_at` | User / Tenant |
| `Role` / `Permission` / `UserRole` | `role_id`, `permission_id`, `user_id`, `scope_id` | Global / Scoped |
| `Tenant` & `QuotaProfile` | `id`, `name`, `status`, `quota_profile_id`, `linux_uid`, `linux_gid` | System / Reseller |
| `Host` & `HostCredential` | `id`, `display_name`, `os_meta`, `status`, `agent_version`, `last_seen_at`, `node_role` | System |
| `FirewallRule` *(Baru v2.1)* | `id`, `host_id`, `direction`, `action`, `protocol`, `port_range`, `source_cidr`, `is_protected`, `status` | System (Host) |
| `SshAccessConfig` & `SshKey` *(Baru v2.1)* | `host_id`, `ssh_port`, `password_auth_enabled`, `key_id`, `label`, `public_key`, `fingerprint` | System (Host) |
| `DnsProvider` *(Baru v2.1)* | `id`, `tenant_id?`, `provider_type`, `name`, `credential_secret_ref`, `status` | System / Tenant |
| `Site` & `SiteRuntime` | `id`, `tenant_id`, `host_id`, `domain`, `doc_root`, `runtime_type`, `php_version`, `ssl_mode`, `dns_provider_id?`, `status` | Tenant |
| `DatabaseResource` & `DatabaseCredential` | `id`, `tenant_id`, `host_id`, `engine`, `db_name`, `username`, `secret_ref`, `privileges` | Tenant |
| `ContainerProject` & `ContainerResource` | `id`, `tenant_id`, `host_id`, `project_name`, `compose_spec_ref`, `env_secret_ref`, `internal_network`, `status` | Tenant |
| `GitDeploymentTrigger` *(Baru v2.1)* | `id`, `tenant_id`, `target_type`, `target_id`, `repo_url`, `branch`, `webhook_secret_ref`, `last_commit_sha`, `enabled` | Tenant |
| `Secret` | `id`, `tenant_id?`, `purpose`, `ciphertext`, `nonce`, `key_version`, `rotated_at`, `revoked_at` | System / Tenant |
| `Job` & `JobAttempt` | `id`, `tenant_id?`, `actor_id`, `host_id`, `operation_type`, `resource_type/id`, `idempotency_key`, `lock_key`, `status`, `attempt_count`, `deadline_at`, `correlation_id` | System / Tenant |
| `DesiredState` & `ActualStateSnapshot` | `id`, `resource_type/id`, `version`, `spec_hash`, `observed_at`, `drift_status` | Resource |
| `Backup` & `BackupArtifact` | `id`, `tenant_id?`, `host_id`, `backup_scope`, `status` (`verified`), `manifest_json`, `sha256`, `storage_ref` | Tenant / System |
| `AlertRule` & `NotificationChannel` *(Baru v2.1)* | `rule_id`, `metric_type`, `threshold`, `cooldown_sec`, `channel_id`, `channel_type`, `target_secret_ref`, `enabled` | System / Tenant |
| `AuditEvent` | `id`, `occurred_at`, `actor_id`, `tenant_id?`, `host_id?`, `action`, `target_type/id`, `outcome`, `correlation_id`, `metadata_redacted` | Append-Only |

---

## 3. Logical ERD (Ringkasan Relasi Utama)

```mermaid
erDiagram
  USER ||--o{ SESSION : owns
  USER ||--o{ MFA_FACTOR : configures
  USER ||--o{ API_CREDENTIAL : issues
  USER ||--o{ USER_ROLE : assigned
  TENANT ||--o{ SITE : owns
  TENANT ||--o{ DATABASE_RESOURCE : owns
  TENANT ||--o{ CONTAINER_PROJECT : owns
  TENANT ||--o{ GIT_DEPLOYMENT_TRIGGER : owns
  TENANT ||--o{ DNS_PROVIDER : configures
  TENANT ||--o{ BACKUP : owns
  TENANT ||--o{ SECRET : scopes
  HOST ||--o{ FIREWALL_RULE : enforces
  HOST ||--o{ SSH_KEY : authorizes
  HOST ||--o{ SITE : hosts
  HOST ||--o{ CONTAINER_PROJECT : hosts
  HOST ||--o{ JOB : executes
  DNS_PROVIDER ||--o{ SITE : validates_ssl
  JOB ||--o{ JOB_ATTEMPT : records
  ALERT_RULE }o--o{ NOTIFICATION_CHANNEL : dispatches
  BACKUP ||--o{ BACKUP_ARTIFACT : contains
```

---

## 4. Strategi Database Terkunci (ADR-001 — Accepted)

### Profil v1.0 (Single-Node) dan seterusnya: **PostgreSQL**
- Dipasang lokal via paket OS; hanya mendengarkan Unix socket / `127.0.0.1`, autentikasi `scram-sha-256`.
- Role aplikasi `rustpanel_app` tanpa superuser dan tanpa hak DDL saat runtime; migrasi memakai role terpisah.
- Backup state panel menggunakan `pg_dump` konsisten (snapshot transaksi).
- Kredensial koneksi disimpan di store secrets / file `0600`, bukan konfigurasi umum.
- Siap multi-node (Fase 5) tanpa migrasi engine.
- Menggunakan advisory/row locks (`SELECT ... FOR UPDATE SKIP LOCKED`) untuk penjadwalan job.

### Aturan Kompatibilitas SQL
- Gunakan tipe data portabel (UUIDv7/ULID sebagai teks, timestamp UTC ISO-8601/integer epoch, JSON teks).
- Hindari fitur spesifik vendor dalam logika bisnis; seluruh migrasi kritis diuji pada CI.

---

## 5. Kebijakan Retensi Data (NFR-OPS-001)

| Tabel / Data | Retensi Default (Dapat Dikonfigurasi) | Mekanisme Pembersihan |
|---|---|---|
| `Session` (kedaluwarsa/revoked) | 7 hari pasca-kedaluwarsa | Background cleanup harian |
| `ActualStateSnapshot` / Telemetry | 30 hari | Rolling pruning harian |
| `Job` & `JobAttempt` (terminal) | 90 hari | Pruning berkala (tetap simpan job `needs_reconciliation`) |
| `AuditEvent` | 365 hari (ekspor CSV/JSON tersedia) | Arsip sebelum pruning oleh Admin |
| `BackupArtifact` | Mengikuti `retention_policy` per tenant | Hapus objek S3/lokal + catat audit |
