//! Repository Tenants, Sites, dan DNS Providers (`SEC-T03`: wajib filter `tenant_id`).
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct TenantRow {
    pub id: Uuid,
    pub name: String,
    pub status: String,
    pub linux_uid: Option<i32>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct SiteRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub domain: String,
    pub doc_root: String,
    pub runtime_type: String,
    pub php_version: Option<String>,
    pub proxy_port: Option<i32>,
    pub ssl_mode: String,
    pub dns_provider_id: Option<Uuid>,
    pub ssl_expires_at: Option<DateTime<Utc>>,
    pub php_settings: serde_json::Value,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct DnsProviderRow {
    pub id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub provider_type: String,
    pub name: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn create_tenant(pool: &PgPool, name: &str) -> Result<TenantRow> {
    let id = Uuid::new_v4();
    let uid: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(linux_uid), 10000) + 1 FROM tenants")
        .fetch_one(pool)
        .await?;
    let row = sqlx::query(
        "INSERT INTO tenants (id, name, linux_uid, linux_gid) VALUES ($1,$2,$3,$3) \
         RETURNING id, name, status, linux_uid, created_at",
    )
    .bind(id)
    .bind(name)
    .bind(uid)
    .fetch_one(pool)
    .await?;
    Ok(TenantRow {
        id: row.get("id"),
        name: row.get("name"),
        status: row.get("status"),
        linux_uid: row.get("linux_uid"),
        created_at: row.get("created_at"),
    })
}

pub async fn list_tenants(pool: &PgPool, scope_tenant: Option<Uuid>) -> Result<Vec<TenantRow>> {
    let rows = sqlx::query(
        "SELECT id, name, status, linux_uid, created_at FROM tenants \
         WHERE status <> 'deleted' AND ($1::uuid IS NULL OR id = $1) ORDER BY created_at DESC LIMIT 100",
    )
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| TenantRow {
            id: r.get("id"),
            name: r.get("name"),
            status: r.get("status"),
            linux_uid: r.get("linux_uid"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn get_tenant(pool: &PgPool, id: Uuid) -> Result<Option<TenantRow>> {
    let row =
        sqlx::query("SELECT id, name, status, linux_uid, created_at FROM tenants WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| TenantRow {
        id: r.get("id"),
        name: r.get("name"),
        status: r.get("status"),
        linux_uid: r.get("linux_uid"),
        created_at: r.get("created_at"),
    }))
}

fn map_site(r: &sqlx::postgres::PgRow) -> SiteRow {
    SiteRow {
        id: r.get("id"),
        tenant_id: r.get("tenant_id"),
        tenant_name: r.get("tenant_name"),
        domain: r.get("domain"),
        doc_root: r.get("doc_root"),
        runtime_type: r.get("runtime_type"),
        php_version: r.get("php_version"),
        proxy_port: r.get("proxy_port"),
        ssl_mode: r.get("ssl_mode"),
        dns_provider_id: r.get("dns_provider_id"),
        ssl_expires_at: r.get("ssl_expires_at"),
        php_settings: r.get("php_settings"),
        status: r.get("status"),
        created_at: r.get("created_at"),
    }
}

pub async fn create_site(
    pool: &PgPool,
    tenant_id: Uuid,
    domain: &str,
    doc_root: &str,
    runtime_type: &str,
    php_version: Option<&str>,
    proxy_port: Option<i32>,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sites (id, tenant_id, domain, doc_root, runtime_type, php_version, proxy_port) \
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(domain)
    .bind(doc_root)
    .bind(runtime_type)
    .bind(php_version)
    .bind(proxy_port)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn list_sites(pool: &PgPool, scope_tenant: Option<Uuid>) -> Result<Vec<SiteRow>> {
    let rows = sqlx::query(
        "SELECT s.*, t.name AS tenant_name FROM sites s JOIN tenants t ON t.id = s.tenant_id \
         WHERE ($1::uuid IS NULL OR s.tenant_id = $1) ORDER BY s.created_at DESC LIMIT 100",
    )
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(map_site).collect())
}

pub async fn get_site(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Option<SiteRow>> {
    let row = sqlx::query(
        "SELECT s.*, t.name AS tenant_name FROM sites s JOIN tenants t ON t.id = s.tenant_id \
         WHERE s.id = $1 AND ($2::uuid IS NULL OR s.tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| map_site(&r)))
}

pub async fn update_site_status(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
    status: &str,
) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE sites SET status = $3, updated_at = now() WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .bind(status)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn update_site_ssl(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
    ssl_mode: &str,
    expires_at: DateTime<Utc>,
) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE sites SET ssl_mode = $3, ssl_expires_at = $4, updated_at = now() \
         WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .bind(ssl_mode)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn update_site_settings(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
    doc_root: &str,
    php_version: Option<&str>,
    php_settings: serde_json::Value,
) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE sites SET doc_root = $3, php_version = COALESCE($4, php_version), \
         php_settings = $5, updated_at = now() \
         WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .bind(doc_root)
    .bind(php_version)
    .bind(php_settings)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn delete_site(pool: &PgPool, id: Uuid, scope_tenant: Option<Uuid>) -> Result<bool> {
    let r = sqlx::query("DELETE FROM sites WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)")
        .bind(id)
        .bind(scope_tenant)
        .execute(pool)
        .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn create_dns_provider(
    pool: &PgPool,
    tenant_id: Option<Uuid>,
    provider_type: &str,
    name: &str,
    ciphertext: &[u8],
    nonce: &[u8],
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO secrets (id, tenant_id, purpose, ciphertext, nonce) VALUES ($1,$2,'dns',$3,$4)",
    )
    .bind(secret_id)
    .bind(tenant_id)
    .bind(ciphertext)
    .bind(nonce)
    .execute(&mut *tx)
    .await?;

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dns_providers (id, tenant_id, provider_type, name, credential_secret_id) \
         VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(provider_type)
    .bind(name)
    .bind(secret_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn list_dns_providers(
    pool: &PgPool,
    scope_tenant: Option<Uuid>,
) -> Result<Vec<DnsProviderRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, provider_type, name, status, created_at FROM dns_providers \
         WHERE ($1::uuid IS NULL OR tenant_id = $1 OR tenant_id IS NULL) ORDER BY created_at DESC LIMIT 50",
    )
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| DnsProviderRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            provider_type: r.get("provider_type"),
            name: r.get("name"),
            status: r.get("status"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn get_dns_provider_secret(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Option<(Option<Uuid>, Vec<u8>, Vec<u8>)>> {
    let row = sqlx::query(
        "SELECT s.tenant_id, s.ciphertext, s.nonce FROM dns_providers d \
         JOIN secrets s ON s.id = d.credential_secret_id \
         WHERE d.id = $1 AND ($2::uuid IS NULL OR d.tenant_id = $2 OR d.tenant_id IS NULL)",
    )
    .bind(id)
    .bind(scope_tenant)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.get("tenant_id"), r.get("ciphertext"), r.get("nonce"))))
}

#[derive(Debug, Clone)]
pub struct SiteFtpUserRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub site_id: Uuid,
    pub username: String,
    pub home_subpath: String,
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn get_site_security(
    pool: &PgPool,
    site_id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Option<serde_json::Value>> {
    sqlx::query_scalar(
        "SELECT security_settings FROM sites WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(site_id)
    .bind(scope_tenant)
    .fetch_optional(pool)
    .await
}

pub async fn update_site_security(
    pool: &PgPool,
    site_id: Uuid,
    scope_tenant: Option<Uuid>,
    settings: &serde_json::Value,
) -> Result<bool> {
    let res = sqlx::query(
        "UPDATE sites SET security_settings = $1, updated_at = now() \
         WHERE id = $2 AND ($3::uuid IS NULL OR tenant_id = $3)",
    )
    .bind(settings)
    .bind(site_id)
    .bind(scope_tenant)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_ftp_users(
    pool: &PgPool,
    site_id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Vec<SiteFtpUserRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, site_id, username, home_subpath, status, expires_at, created_at \
         FROM site_ftp_users \
         WHERE site_id = $1 AND ($2::uuid IS NULL OR tenant_id = $2) \
         ORDER BY created_at DESC LIMIT 100",
    )
    .bind(site_id)
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| SiteFtpUserRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            site_id: r.get("site_id"),
            username: r.get("username"),
            home_subpath: r.get("home_subpath"),
            status: r.get("status"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn create_ftp_user(
    pool: &PgPool,
    tenant_id: Uuid,
    site_id: Uuid,
    username: &str,
    home_subpath: &str,
    ciphertext: &[u8],
    nonce: &[u8],
    expires_at: Option<DateTime<Utc>>,
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO secrets (id, tenant_id, purpose, ciphertext, nonce) \
         VALUES ($1, $2, 'ftp_user', $3, $4)",
    )
    .bind(secret_id)
    .bind(tenant_id)
    .bind(ciphertext)
    .bind(nonce)
    .execute(&mut *tx)
    .await?;

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO site_ftp_users (id, tenant_id, site_id, username, home_subpath, secret_id, expires_at, status) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'active')",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(site_id)
    .bind(username)
    .bind(home_subpath)
    .bind(secret_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_ftp_user(
    pool: &PgPool,
    id: Uuid,
    site_id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<Option<String>> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "DELETE FROM site_ftp_users \
         WHERE id = $1 AND site_id = $2 AND ($3::uuid IS NULL OR tenant_id = $3) \
         RETURNING secret_id, username",
    )
    .bind(id)
    .bind(site_id)
    .bind(scope_tenant)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    let sid: Uuid = r.get("secret_id");
    let username: String = r.get("username");
    sqlx::query("DELETE FROM secrets WHERE id = $1")
        .bind(sid)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(username))
}

pub async fn list_expired_ftp_users(pool: &PgPool) -> Result<Vec<(Uuid, String)>> {
    let rows = sqlx::query(
        "SELECT id, username FROM site_ftp_users \
         WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at <= now() \
         LIMIT 50",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get("id"), r.get("username")))
        .collect())
}

pub async fn mark_ftp_user_expired(pool: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE site_ftp_users SET status = 'expired' WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_dns_provider(
    pool: &PgPool,
    id: Uuid,
    scope_tenant: Option<Uuid>,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let secret_id: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM dns_providers WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2) \
         RETURNING credential_secret_id",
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
