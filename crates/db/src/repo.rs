//! Repository SQLx. Query runtime (bukan macro) agar build tidak butuh DB.
//! Semua query bertenant memfilter `tenant_id` dari sesi server.
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub status: String,
    pub locked_until: Option<DateTime<Utc>>,
    pub role: Option<String>,
    pub tenant_id: Option<Uuid>,
}

const USER_SELECT: &str = "SELECT u.id, u.username, u.password_hash, u.status, u.locked_until, \
    r.role, r.tenant_id FROM users u LEFT JOIN user_roles r ON r.user_id = u.id";

fn map_user(r: &sqlx::postgres::PgRow) -> UserRow {
    UserRow {
        id: r.get("id"),
        username: r.get("username"),
        password_hash: r.get("password_hash"),
        status: r.get("status"),
        locked_until: r.get("locked_until"),
        role: r.get("role"),
        tenant_id: r.get("tenant_id"),
    }
}

pub async fn find_user_by_username(pool: &PgPool, username: &str) -> Result<Option<UserRow>> {
    let q = format!("{USER_SELECT} WHERE u.username = $1");
    Ok(sqlx::query(&q)
        .bind(username)
        .fetch_optional(pool)
        .await?
        .map(|r| map_user(&r)))
}

pub async fn count_users(pool: &PgPool) -> Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(pool)
        .await
}

pub async fn create_user(
    pool: &PgPool,
    username: &str,
    password_hash: &str,
    role: &str,
    tenant_id: Option<Uuid>,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO users (id, username, password_hash) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(username)
        .bind(password_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO user_roles (user_id, role, tenant_id) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(role)
        .bind(tenant_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

/// Naikkan counter gagal; kunci akun 15 menit setelah 5 kegagalan beruntun.
pub async fn record_login_failure(pool: &PgPool, user_id: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE users SET failed_logins = CASE WHEN failed_logins + 1 >= 5 THEN 0 ELSE failed_logins + 1 END, \
         locked_until = CASE WHEN failed_logins + 1 >= 5 THEN now() + interval '15 minutes' ELSE locked_until END \
         WHERE id = $1",
    )
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn reset_login_failures(pool: &PgPool, user_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE users SET failed_logins = 0, locked_until = NULL WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn is_user_locked(pool: &PgPool, user_id: Uuid) -> Result<bool> {
    let locked: Option<bool> =
        sqlx::query_scalar("SELECT COALESCE(locked_until > now(), false) FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(locked.unwrap_or(false))
}

// ---------- sesi ----------
#[derive(Debug, Clone)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub mfa_verified: bool,
    pub role: String,
    pub tenant_id: Option<Uuid>,
}

pub async fn create_session(
    pool: &PgPool,
    user_id: Uuid,
    token_hash: &[u8],
    csrf_hash: &[u8],
    ttl_hours: i32,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, csrf_hash, expires_at) \
         VALUES ($1,$2,$3,$4, now() + make_interval(hours => $5))",
    )
    .bind(id)
    .bind(user_id)
    .bind(token_hash)
    .bind(csrf_hash)
    .bind(ttl_hours)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn find_session(pool: &PgPool, token_hash: &[u8]) -> Result<Option<SessionRow>> {
    let row = sqlx::query(
        "SELECT s.id, s.user_id, u.username, s.mfa_verified, r.role, r.tenant_id \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         JOIN user_roles r ON r.user_id = u.id \
         WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now() AND u.status = 'active'",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| SessionRow {
        id: r.get("id"),
        user_id: r.get("user_id"),
        username: r.get("username"),
        mfa_verified: r.get("mfa_verified"),
        role: r.get("role"),
        tenant_id: r.get("tenant_id"),
    }))
}

pub async fn revoke_session(pool: &PgPool, session_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_session_mfa(pool: &PgPool, session_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE sessions SET mfa_verified = TRUE WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------- MFA ----------
#[derive(Debug, Clone)]
pub struct MfaRow {
    pub id: Uuid,
    pub enabled: bool,
    pub last_used_step: Option<i64>,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub tenant_id: Option<Uuid>,
}

pub async fn get_mfa(pool: &PgPool, user_id: Uuid) -> Result<Option<MfaRow>> {
    let row = sqlx::query(
        "SELECT m.id, m.enabled_at IS NOT NULL AS enabled, m.last_used_step, s.ciphertext, s.nonce, s.tenant_id \
         FROM mfa_factors m JOIN secrets s ON s.id = m.secret_id \
         WHERE m.user_id = $1 AND m.type = 'totp' AND s.revoked_at IS NULL",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| MfaRow {
        id: r.get("id"),
        enabled: r.get("enabled"),
        last_used_step: r.get("last_used_step"),
        ciphertext: r.get("ciphertext"),
        nonce: r.get("nonce"),
        tenant_id: r.get("tenant_id"),
    }))
}

/// Buat/ganti faktor TOTP yang BELUM aktif. Faktor aktif tidak boleh ditimpa.
pub async fn create_pending_mfa(
    pool: &PgPool,
    user_id: Uuid,
    ciphertext: &[u8],
    nonce: &[u8],
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let active: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mfa_factors WHERE user_id = $1 AND type='totp' AND enabled_at IS NOT NULL",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active.is_some() {
        return Ok(false);
    }
    sqlx::query("DELETE FROM mfa_factors WHERE user_id = $1 AND type='totp'")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let secret_id = Uuid::new_v4();
    sqlx::query("INSERT INTO secrets (id, purpose, ciphertext, nonce) VALUES ($1,'totp',$2,$3)")
        .bind(secret_id)
        .bind(ciphertext)
        .bind(nonce)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO mfa_factors (id, user_id, secret_id) VALUES ($1,$2,$3)")
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(secret_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// Tandai step TOTP terpakai (anti-replay). `false` jika step sudah pernah dipakai.
pub async fn use_mfa_step(pool: &PgPool, mfa_id: Uuid, step: i64) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE mfa_factors SET last_used_step = $2, enabled_at = COALESCE(enabled_at, now()) \
         WHERE id = $1 AND (last_used_step IS NULL OR last_used_step < $2)",
    )
    .bind(mfa_id)
    .bind(step)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

// ---------- audit ----------
pub async fn audit(
    pool: &PgPool,
    actor_id: Option<Uuid>,
    tenant_id: Option<Uuid>,
    action: &str,
    target: Option<(&str, &str)>,
    outcome: &str,
    metadata: serde_json::Value,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit_events (actor_id, tenant_id, action, target_type, target_id, outcome, metadata) \
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(actor_id)
    .bind(tenant_id)
    .bind(action)
    .bind(target.map(|t| t.0))
    .bind(target.map(|t| t.1))
    .bind(outcome)
    .bind(metadata)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AuditRow {
    pub id: i64,
    pub occurred_at: DateTime<Utc>,
    pub actor_id: Option<Uuid>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub outcome: String,
}

pub async fn list_audit(
    pool: &PgPool,
    before_id: Option<i64>,
    limit: i64,
) -> Result<Vec<AuditRow>> {
    let rows = sqlx::query(
        "SELECT id, occurred_at, actor_id, action, target_type, target_id, outcome FROM audit_events \
         WHERE ($1::bigint IS NULL OR id < $1) ORDER BY id DESC LIMIT $2",
    )
    .bind(before_id)
    .bind(limit.clamp(1, 100))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| AuditRow {
            id: r.get("id"),
            occurred_at: r.get("occurred_at"),
            actor_id: r.get("actor_id"),
            action: r.get("action"),
            target_type: r.get("target_type"),
            target_id: r.get("target_id"),
            outcome: r.get("outcome"),
        })
        .collect())
}

// ---------- Admin Users, Instance Settings, & Backups (Prioritas 4) ----------
#[derive(Debug, Clone)]
pub struct AdminUserRow {
    pub id: Uuid,
    pub username: String,
    pub status: String,
    pub role: String,
    pub tenant_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_users(pool: &PgPool) -> Result<Vec<AdminUserRow>> {
    let rows = sqlx::query(
        "SELECT u.id, u.username, u.status, COALESCE(r.role, 'tenant_member') AS role, r.tenant_id, u.created_at \
         FROM users u LEFT JOIN user_roles r ON r.user_id = u.id \
         ORDER BY u.created_at DESC LIMIT 100",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| AdminUserRow {
            id: r.get("id"),
            username: r.get("username"),
            status: r.get("status"),
            role: r.get("role"),
            tenant_id: r.get("tenant_id"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn count_system_admins(pool: &PgPool) -> Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM user_roles WHERE role = 'system_admin'")
        .fetch_one(pool)
        .await
}

pub async fn update_user_password(
    pool: &PgPool,
    user_id: Uuid,
    password_hash: &str,
) -> Result<bool> {
    let res = sqlx::query("UPDATE users SET password_hash = $1, locked_until = NULL WHERE id = $2")
        .bind(password_hash)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete_user_by_id(pool: &PgPool, user_id: Uuid) -> Result<bool> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE jobs SET actor_id = NULL WHERE actor_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let _ = sqlx::query("UPDATE ai_security_audits SET created_by = NULL WHERE created_by = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await;
    sqlx::query("DELETE FROM api_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM user_site_assignments WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let mfa_secrets: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM mfa_factors WHERE user_id = $1 RETURNING secret_id")
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let res = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for sid in mfa_secrets {
        let _ = sqlx::query("DELETE FROM secrets WHERE id = $1")
            .bind(sid)
            .execute(&mut *tx)
            .await;
    }
    tx.commit().await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_user_site_ids(pool: &PgPool, user_id: Uuid) -> Result<Vec<Uuid>> {
    let rows: Vec<Uuid> = sqlx::query_scalar(
        "SELECT site_id FROM user_site_assignments WHERE user_id = $1 ORDER BY created_at ASC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn list_all_user_site_assignments(pool: &PgPool) -> Result<Vec<(Uuid, Uuid)>> {
    let rows = sqlx::query("SELECT user_id, site_id FROM user_site_assignments")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get::<Uuid, _>("user_id"), r.get::<Uuid, _>("site_id")))
        .collect())
}

pub async fn set_user_site_assignments(
    pool: &PgPool,
    user_id: Uuid,
    site_ids: &[Uuid],
) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM user_site_assignments WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for sid in site_ids {
        sqlx::query(
            "INSERT INTO user_site_assignments (user_id, site_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(sid)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn user_has_site_access(pool: &PgPool, user_id: Uuid, site_id: Uuid) -> Result<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_site_assignments WHERE user_id = $1 AND site_id = $2)",
    )
    .bind(user_id)
    .bind(site_id)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

pub async fn get_instance_settings(pool: &PgPool) -> Result<Vec<(String, String)>> {
    let rows = sqlx::query("SELECT key, value FROM instance_settings ORDER BY key ASC")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get("key"), r.get("value")))
        .collect())
}

pub async fn set_instance_setting(pool: &PgPool, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO instance_settings (key, value, updated_at) VALUES ($1, $2, now()) \
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct BackupTargetRow {
    pub id: Uuid,
    pub name: String,
    pub target_type: String,
    pub endpoint: String,
    pub retention_days: i32,
    pub schedule_cron: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BackupRunRow {
    pub id: Uuid,
    pub target_id: Uuid,
    pub target_name: String,
    pub status: String,
    pub size_bytes: i64,
    pub sha256_manifest: String,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_backup_targets(pool: &PgPool) -> Result<Vec<BackupTargetRow>> {
    let rows = sqlx::query(
        "SELECT id, name, target_type, endpoint, retention_days, schedule_cron, created_at \
         FROM backup_targets ORDER BY created_at DESC LIMIT 50",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| BackupTargetRow {
            id: r.get("id"),
            name: r.get("name"),
            target_type: r.get("target_type"),
            endpoint: r.get("endpoint"),
            retention_days: r.get("retention_days"),
            schedule_cron: r.get("schedule_cron"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_backup_target(
    pool: &PgPool,
    name: &str,
    target_type: &str,
    endpoint: &str,
    retention_days: i32,
    schedule_cron: &str,
    secret: Option<(&[u8], &[u8])>,
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = if let Some((ct, nonce)) = secret {
        let sid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO secrets (id, purpose, ciphertext, nonce) VALUES ($1, 'backup_target', $2, $3)",
        )
        .bind(sid)
        .bind(ct)
        .bind(nonce)
        .execute(&mut *tx)
        .await?;
        Some(sid)
    } else {
        None
    };
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO backup_targets (id, name, target_type, endpoint, retention_days, schedule_cron, secret_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(name)
    .bind(target_type)
    .bind(endpoint)
    .bind(retention_days)
    .bind(schedule_cron)
    .bind(secret_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn get_backup_target_secret(
    pool: &PgPool,
    target_id: Uuid,
) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let row = sqlx::query(
        "SELECT s.ciphertext, s.nonce \
         FROM backup_targets b \
         JOIN secrets s ON s.id = b.secret_id \
         WHERE b.id = $1 AND s.revoked_at IS NULL",
    )
    .bind(target_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.get("ciphertext"), r.get("nonce"))))
}

#[allow(clippy::too_many_arguments)]
pub async fn update_backup_target(
    pool: &PgPool,
    id: Uuid,
    name: &str,
    target_type: &str,
    endpoint: &str,
    retention_days: i32,
    schedule_cron: &str,
    new_secret: Option<(&[u8], &[u8])>,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let prev: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT secret_id FROM backup_targets WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(prev_secret_id) = prev else {
        return Ok(false);
    };

    let secret_id = if let Some((ct, nonce)) = new_secret {
        let sid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO secrets (id, purpose, ciphertext, nonce) VALUES ($1, 'backup_target', $2, $3)",
        )
        .bind(sid)
        .bind(ct)
        .bind(nonce)
        .execute(&mut *tx)
        .await?;
        Some(sid)
    } else {
        prev_secret_id
    };

    sqlx::query(
        "UPDATE backup_targets \
         SET name = $1, target_type = $2, endpoint = $3, retention_days = $4, schedule_cron = $5, secret_id = $6 \
         WHERE id = $7",
    )
    .bind(name)
    .bind(target_type)
    .bind(endpoint)
    .bind(retention_days)
    .bind(schedule_cron)
    .bind(secret_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    if new_secret.is_some() {
        if let Some(old_sid) = prev_secret_id {
            let _ = sqlx::query("DELETE FROM secrets WHERE id = $1")
                .bind(old_sid)
                .execute(&mut *tx)
                .await;
        }
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn delete_backup_target(pool: &PgPool, id: Uuid) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query("DELETE FROM backup_targets WHERE id = $1 RETURNING secret_id")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(r) = row else {
        return Ok(false);
    };
    let secret_id: Option<Uuid> = r.get("secret_id");
    if let Some(sid) = secret_id {
        sqlx::query("DELETE FROM secrets WHERE id = $1")
            .bind(sid)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn list_backup_runs(pool: &PgPool, limit: i64) -> Result<Vec<BackupRunRow>> {
    let rows = sqlx::query(
        "SELECT r.id, r.target_id, t.name AS target_name, r.status, r.size_bytes, r.sha256_manifest, r.notes, r.created_at \
         FROM backup_runs r JOIN backup_targets t ON t.id = r.target_id \
         ORDER BY r.created_at DESC LIMIT $1",
    )
    .bind(limit.clamp(1, 100))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| BackupRunRow {
            id: r.get("id"),
            target_id: r.get("target_id"),
            target_name: r.get("target_name"),
            status: r.get("status"),
            size_bytes: r.get("size_bytes"),
            sha256_manifest: r.get("sha256_manifest"),
            notes: r.get("notes"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_backup_run(
    pool: &PgPool,
    target_id: Uuid,
    status: &str,
    size_bytes: i64,
    sha256_manifest: &str,
    notes: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO backup_runs (id, target_id, status, size_bytes, sha256_manifest, notes) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(target_id)
    .bind(status)
    .bind(size_bytes)
    .bind(sha256_manifest)
    .bind(notes)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn get_backup_run(pool: &PgPool, id: Uuid) -> Result<Option<BackupRunRow>> {
    let row = sqlx::query(
        "SELECT r.id, r.target_id, t.name AS target_name, r.status, r.size_bytes, r.sha256_manifest, r.notes, r.created_at \
         FROM backup_runs r JOIN backup_targets t ON t.id = r.target_id \
         WHERE r.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| BackupRunRow {
        id: r.get("id"),
        target_id: r.get("target_id"),
        target_name: r.get("target_name"),
        status: r.get("status"),
        size_bytes: r.get("size_bytes"),
        sha256_manifest: r.get("sha256_manifest"),
        notes: r.get("notes"),
        created_at: r.get("created_at"),
    }))
}

pub async fn delete_backup_run(pool: &PgPool, id: Uuid) -> Result<bool> {
    let res = sqlx::query("DELETE FROM backup_runs WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

// ---------- Alert Channels & Scoped API Tokens (EPIC-402) ----------
#[derive(Debug, Clone)]
pub struct AlertChannelRow {
    pub id: Uuid,
    pub name: String,
    pub channel_type: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ApiTokenRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_alert_channels(pool: &PgPool) -> Result<Vec<AlertChannelRow>> {
    let rows = sqlx::query(
        "SELECT id, name, channel_type, enabled, created_at FROM alert_channels ORDER BY created_at DESC LIMIT 50",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| AlertChannelRow {
            id: r.get("id"),
            name: r.get("name"),
            channel_type: r.get("channel_type"),
            enabled: r.get("enabled"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn get_alert_channel_secret(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<(String, String, Vec<u8>, Vec<u8>)>> {
    let row = sqlx::query(
        "SELECT a.name, a.channel_type, s.ciphertext, s.nonce \
         FROM alert_channels a JOIN secrets s ON s.id = a.secret_id \
         WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| {
        (
            r.get("name"),
            r.get("channel_type"),
            r.get("ciphertext"),
            r.get("nonce"),
        )
    }))
}

pub async fn create_alert_channel(
    pool: &PgPool,
    name: &str,
    channel_type: &str,
    ciphertext: &[u8],
    nonce: &[u8],
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO secrets (id, purpose, ciphertext, nonce) VALUES ($1, 'alert_channel', $2, $3)",
    )
    .bind(secret_id)
    .bind(ciphertext)
    .bind(nonce)
    .execute(&mut *tx)
    .await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO alert_channels (id, name, channel_type, secret_id) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(name)
    .bind(channel_type)
    .bind(secret_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_alert_channel(pool: &PgPool, id: Uuid) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let secret_id: Option<Uuid> =
        sqlx::query_scalar("DELETE FROM alert_channels WHERE id = $1 RETURNING secret_id")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(sid) = secret_id else {
        return Ok(false);
    };
    sqlx::query("DELETE FROM secrets WHERE id = $1")
        .bind(sid)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn list_api_tokens(pool: &PgPool, user_id: Uuid) -> Result<Vec<ApiTokenRow>> {
    let rows = sqlx::query(
        "SELECT id, user_id, name, token_prefix, scopes, expires_at, created_at \
         FROM api_tokens WHERE user_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| ApiTokenRow {
            id: r.get("id"),
            user_id: r.get("user_id"),
            name: r.get("name"),
            token_prefix: r.get("token_prefix"),
            scopes: r.get("scopes"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_api_token(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    token_prefix: &str,
    token_hash: &str,
    scopes: &[String],
    expires_at: DateTime<Utc>,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO api_tokens (id, user_id, name, token_prefix, token_hash, scopes, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(token_prefix)
    .bind(token_hash)
    .bind(scopes)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn revoke_api_token(pool: &PgPool, id: Uuid, user_id: Uuid) -> Result<bool> {
    let res = sqlx::query("DELETE FROM api_tokens WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}
