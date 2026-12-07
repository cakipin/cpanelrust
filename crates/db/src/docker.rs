//! Repository Docker Compose Projects & Registry Credentials (`SEC-T03` + 0 orphan secrets).
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub project_name: String,
    pub compose_yaml: String,
    pub internal_network: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct RegistryRow {
    pub id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub name: String,
    pub registry_url: String,
    pub username: String,
    pub created_at: DateTime<Utc>,
}

pub async fn upsert_project(
    pool: &PgPool,
    tenant_id: Uuid,
    project_name: &str,
    compose_yaml: &str,
    internal_network: &str,
    status: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let row_id: Uuid = sqlx::query_scalar(
        "INSERT INTO container_projects (id, tenant_id, project_name, compose_yaml, internal_network, status) \
         VALUES ($1,$2,$3,$4,$5,$6) \
         ON CONFLICT (tenant_id, project_name) DO UPDATE \
         SET compose_yaml = EXCLUDED.compose_yaml, status = EXCLUDED.status, updated_at = now() \
         RETURNING id",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(project_name)
    .bind(compose_yaml)
    .bind(internal_network)
    .bind(status)
    .fetch_one(pool)
    .await?;
    Ok(row_id)
}

pub async fn list_projects(pool: &PgPool, scope_tenant: Option<Uuid>) -> Result<Vec<ProjectRow>> {
    let rows = sqlx::query(
        "SELECT p.*, t.name AS tenant_name FROM container_projects p JOIN tenants t ON t.id = p.tenant_id \
         WHERE ($1::uuid IS NULL OR p.tenant_id = $1) ORDER BY p.updated_at DESC LIMIT 100",
    )
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| ProjectRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            tenant_name: r.get("tenant_name"),
            project_name: r.get("project_name"),
            compose_yaml: r.get("compose_yaml"),
            internal_network: r.get("internal_network"),
            status: r.get("status"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn delete_project(pool: &PgPool, id: Uuid, scope_tenant: Option<Uuid>) -> Result<bool> {
    let r = sqlx::query(
        "DELETE FROM container_projects WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(id)
    .bind(scope_tenant)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn create_registry(
    pool: &PgPool,
    tenant_id: Option<Uuid>,
    name: &str,
    registry_url: &str,
    username: &str,
    ciphertext: &[u8],
    nonce: &[u8],
) -> Result<Uuid> {
    let mut tx = pool.begin().await?;
    let secret_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO secrets (id, tenant_id, purpose, ciphertext, nonce) VALUES ($1,$2,'registry',$3,$4)",
    )
    .bind(secret_id)
    .bind(tenant_id)
    .bind(ciphertext)
    .bind(nonce)
    .execute(&mut *tx)
    .await?;

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO registry_credentials (id, tenant_id, name, registry_url, username, secret_id) \
         VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(name)
    .bind(registry_url)
    .bind(username)
    .bind(secret_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn list_registries(
    pool: &PgPool,
    scope_tenant: Option<Uuid>,
) -> Result<Vec<RegistryRow>> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, name, registry_url, username, created_at FROM registry_credentials \
         WHERE ($1::uuid IS NULL OR tenant_id = $1 OR tenant_id IS NULL) ORDER BY created_at DESC LIMIT 50",
    )
    .bind(scope_tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| RegistryRow {
            id: r.get("id"),
            tenant_id: r.get("tenant_id"),
            name: r.get("name"),
            registry_url: r.get("registry_url"),
            username: r.get("username"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn delete_registry(pool: &PgPool, id: Uuid, scope_tenant: Option<Uuid>) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let secret_id: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM registry_credentials WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2) \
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
