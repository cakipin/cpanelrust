//! Repository Databases, Cron Jobs, Firewall Rules, & SSH Keys (`SEC-T03`, `FW-T01`).
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct DbResourceRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub site_id: Option<Uuid>,
    pub engine: String,
    pub db_name: String,
    pub db_user: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CronRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub site_id: Uuid,
    pub schedule: String,
    pub command: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct FirewallRuleRow {
    pub id: Uuid,
    pub action: String,
    pub protocol: String,
    pub port: i32,
    pub source_cidr: String,
    pub comment: String,
    pub is_protected: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct SshKeyRow {
    pub id: Uuid,
    pub label: String,
    pub public_key: String,
    pub fingerprint: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub struct NewDbResource<'a> {
    pub tenant_id: Uuid,
    pub site_id: Option<Uuid>,
    pub engine: &'a str,
    pub db_name: &'a str,
    pub db_user: &'a str,
    pub ciphertext: &'a [u8],
    pub nonce: &'a [u8],
}

pub async fn get_database_secret(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let row = sqlx::query(
        "SELECT s.ciphertext, s.nonce FROM database_resources d \
         JOIN secrets s ON s.id = d.secret_id \
         WHERE d.id = $1 AND ($2::uuid IS NULL OR d.tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.get("ciphertext"), r.get("nonce"))))
}

pub async fn update_database_secret(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
    ciphertext: &[u8],
    nonce: &[u8],
) -> Result<bool> {
    let res = sqlx::query(
        "UPDATE secrets s \
            SET ciphertext = $1, nonce = $2 \
           FROM database_resources d \
          WHERE d.secret_id = s.id \
            AND d.id = $3 \
            AND ($4::uuid IS NULL OR d.tenant_id = $4)",
    )
    .bind(ciphertext)
    .bind(nonce)
    .bind(id)
    .bind(scope_tenant)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn create_database(pool: &PgPool, new: NewDbResource<'_>) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO secrets (id, tenant_id, purpose, ciphertext, nonce) VALUES ($1,$2,'db_pass',$3,$4)",
    )
    .bind(secret_id)
    .bind(new.tenant_id)
    .bind(new.ciphertext)
    .bind(new.nonce)
    .execute(&mut *tx)
    .await?;

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO database_resources (id, tenant_id, site_id, engine, db_name, db_user, secret_id) \
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(new.tenant_id)
    .bind(new.site_id)
    .bind(new.engine)
    .bind(new.db_name)
    .bind(new.db_user)
    .bind(secret_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn list_databases(
    pool: &PgPool,
    scope_tenant: Option<Uuid>,
    site_id: Option<Uuid>,
) -> Result<Vec<DbResourceRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, site_id, engine, db_name, db_user, status, created_at \
         FROM database_resources \
         WHERE ($1::uuid IS NULL OR tenant_id = $1) AND ($2::uuid IS NULL OR site_id = $2) \
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(scope_tenant)
    .bind(site_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| DbResourceRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            site_id: r.get("site_id"),
            engine: r.get("engine"),
            db_name: r.get("db_name"),
            db_user: r.get("db_user"),
            status: r.get("status"),
            created_at: r.get("created_at"),
        })
        .collect())
}

#[derive(Debug, Clone)]
pub struct DatabaseManifestRow {
    pub tenant_id: Uuid,
    pub site_id: Option<Uuid>,
    pub domain: Option<String>,
    pub engine: String,
    pub db_name: String,
    pub db_user: String,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
}

pub async fn list_database_manifests(pool: &PgPool) -> Result<Vec<DatabaseManifestRow>> {
    let rows = sqlx::query(
        "SELECT d.tenant_id, d.site_id, st.domain, d.engine, d.db_name, d.db_user, s.ciphertext, s.nonce \
         FROM database_resources d \
         JOIN secrets s ON s.id = d.secret_id \
         LEFT JOIN sites st ON st.id = d.site_id \
         ORDER BY d.created_at DESC LIMIT 500",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| DatabaseManifestRow {
            tenant_id: r.get("tenant_id"),
            site_id: r.get("site_id"),
            domain: r.get("domain"),
            engine: r.get("engine"),
            db_name: r.get("db_name"),
            db_user: r.get("db_user"),
            ciphertext: r.get("ciphertext"),
            nonce: r.get("nonce"),
        })
        .collect())
}

pub async fn delete_database(pool: &PgPool, id: Uuid, scope_tenant: Option<Uuid>) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let secret_id: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM database_resources WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2) \
         RETURNING secret_id",
    )
    .bind(id)
    .bind(scope_tenant)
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

pub async fn create_cron(
    pool: &PgPool,
    tenant_id: Uuid,
    site_id: Uuid,
    schedule: &str,
    command: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO cron_jobs (id, tenant_id, site_id, schedule, command) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(site_id)
    .bind(schedule)
    .bind(command)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn list_crons(
    pool: &PgPool,
    site_id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Vec<CronRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, site_id, schedule, command, enabled, created_at FROM cron_jobs \
         WHERE site_id = $1 AND ($2::uuid IS NULL OR tenant_id = $2) ORDER BY created_at DESC LIMIT 100",
    )
    .bind(site_id)
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| CronRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            site_id: r.get("site_id"),
            schedule: r.get("schedule"),
            command: r.get("command"),
            enabled: r.get("enabled"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn list_tenant_crons(pool: &PgPool, tenant_id: Uuid) -> Result<Vec<CronRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, site_id, schedule, command, enabled, created_at FROM cron_jobs \
         WHERE tenant_id = $1 AND enabled = TRUE ORDER BY created_at ASC LIMIT 100",
    )
    .bind(tenant_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| CronRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            site_id: r.get("site_id"),
            schedule: r.get("schedule"),
            command: r.get("command"),
            enabled: r.get("enabled"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn delete_cron(pool: &PgPool, id: Uuid, scope_tenant: Option<Uuid>) -> Result<bool> {
    let r =
        sqlx::query("DELETE FROM cron_jobs WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)")
            .bind(id)
            .bind(scope_tenant)
            .execute(pool)
            .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn list_firewall_rules(pool: &PgPool) -> Result<Vec<FirewallRuleRow>> {
    let rows = sqlx::query(
        "SELECT id, action, protocol, port, source_cidr, comment, is_protected, created_at \
         FROM firewall_rules ORDER BY is_protected DESC, port ASC LIMIT 200",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| FirewallRuleRow {
            id: r.get("id"),
            action: r.get("action"),
            protocol: r.get("protocol"),
            port: r.get("port"),
            source_cidr: r.get("source_cidr"),
            comment: r.get("comment"),
            is_protected: r.get("is_protected"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_firewall_rule(
    pool: &PgPool,
    action: &str,
    protocol: &str,
    port: i32,
    source_cidr: &str,
    comment: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO firewall_rules (id, action, protocol, port, source_cidr, comment) \
         VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(action)
    .bind(protocol)
    .bind(port)
    .bind(source_cidr)
    .bind(comment)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn delete_firewall_rule(pool: &PgPool, id: Uuid) -> Result<bool> {
    // Anti-lockout: rule berflag is_protected tidak pernah bisa dihapus via API.
    let r = sqlx::query("DELETE FROM firewall_rules WHERE id = $1 AND is_protected = FALSE")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn reset_safe_firewall_rules(pool: &PgPool) -> Result<()> {
    sqlx::query("DELETE FROM firewall_rules WHERE is_protected = FALSE")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_ssh_keys(pool: &PgPool) -> Result<Vec<SshKeyRow>> {
    let rows = sqlx::query(
        "SELECT id, label, public_key, fingerprint, expires_at, created_at FROM ssh_keys ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| SshKeyRow {
            id: r.get("id"),
            label: r.get("label"),
            public_key: r.get("public_key"),
            fingerprint: r.get("fingerprint"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_ssh_key(
    pool: &PgPool,
    label: &str,
    public_key: &str,
    fingerprint: &str,
    expires_at: Option<DateTime<Utc>>,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ssh_keys (id, label, public_key, fingerprint, expires_at) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(label)
    .bind(public_key)
    .bind(fingerprint)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn purge_expired_ssh_keys(pool: &PgPool) -> Result<u64> {
    let res =
        sqlx::query("DELETE FROM ssh_keys WHERE expires_at IS NOT NULL AND expires_at <= now()")
            .execute(pool)
            .await?;
    Ok(res.rows_affected())
}

pub async fn delete_ssh_key(pool: &PgPool, id: Uuid) -> Result<bool> {
    let r = sqlx::query("DELETE FROM ssh_keys WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(r.rows_affected() == 1)
}
