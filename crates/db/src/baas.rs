//! Repository Mini-BaaS (`baas_projects` & `baas_api_keys`).
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Result, Row};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BaasProjectRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub database_id: Uuid,
    pub db_name: String,
    pub db_user: String,
    pub engine: String,
    pub status: String,
    pub allowed_origins: Vec<String>,
    pub max_rows_per_request: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BaasApiKeyRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub role: String,
    pub key_prefix: String,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct VerifiedBaasKey {
    pub project: BaasProjectRow,
    pub key_id: Uuid,
    pub role: String,
}

fn map_project(r: &sqlx::postgres::PgRow) -> BaasProjectRow {
    BaasProjectRow {
        id: r.get("id"),
        tenant_id: r.get("tenant_id"),
        database_id: r.get("database_id"),
        db_name: r.get("db_name"),
        db_user: r.get("db_user"),
        engine: r.get("engine"),
        status: r.get("status"),
        allowed_origins: r.get("allowed_origins"),
        max_rows_per_request: r.get("max_rows_per_request"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

fn map_key(r: &sqlx::postgres::PgRow) -> BaasApiKeyRow {
    BaasApiKeyRow {
        id: r.get("id"),
        project_id: r.get("project_id"),
        name: r.get("name"),
        role: r.get("role"),
        key_prefix: r.get("key_prefix"),
        revoked_at: r.get("revoked_at"),
        created_at: r.get("created_at"),
    }
}

pub async fn get_project_by_database(
    pool: &PgPool,
    database_id: Uuid,
    tenant_scope: Option<Uuid>,
) -> Result<Option<BaasProjectRow>> {
    let row = match tenant_scope {
        Some(tid) => {
            sqlx::query(
                "SELECT p.id, p.tenant_id, p.database_id, d.db_name, d.db_user, d.engine, \
                 p.status, p.allowed_origins, p.max_rows_per_request, p.created_at, p.updated_at \
                 FROM baas_projects p JOIN database_resources d ON d.id = p.database_id \
                 WHERE p.database_id = $1 AND p.tenant_id = $2",
            )
            .bind(database_id)
            .bind(tid)
            .fetch_optional(pool)
            .await?
        }
        None => {
            sqlx::query(
                "SELECT p.id, p.tenant_id, p.database_id, d.db_name, d.db_user, d.engine, \
                 p.status, p.allowed_origins, p.max_rows_per_request, p.created_at, p.updated_at \
                 FROM baas_projects p JOIN database_resources d ON d.id = p.database_id \
                 WHERE p.database_id = $1",
            )
            .bind(database_id)
            .fetch_optional(pool)
            .await?
        }
    };
    Ok(row.as_ref().map(map_project))
}

pub async fn get_project_by_id(
    pool: &PgPool,
    project_id: Uuid,
    tenant_scope: Option<Uuid>,
) -> Result<Option<BaasProjectRow>> {
    let row = match tenant_scope {
        Some(tid) => {
            sqlx::query(
                "SELECT p.id, p.tenant_id, p.database_id, d.db_name, d.db_user, d.engine, \
                 p.status, p.allowed_origins, p.max_rows_per_request, p.created_at, p.updated_at \
                 FROM baas_projects p JOIN database_resources d ON d.id = p.database_id \
                 WHERE p.id = $1 AND p.tenant_id = $2",
            )
            .bind(project_id)
            .bind(tid)
            .fetch_optional(pool)
            .await?
        }
        None => {
            sqlx::query(
                "SELECT p.id, p.tenant_id, p.database_id, d.db_name, d.db_user, d.engine, \
                 p.status, p.allowed_origins, p.max_rows_per_request, p.created_at, p.updated_at \
                 FROM baas_projects p JOIN database_resources d ON d.id = p.database_id \
                 WHERE p.id = $1",
            )
            .bind(project_id)
            .fetch_optional(pool)
            .await?
        }
    };
    Ok(row.as_ref().map(map_project))
}

pub async fn create_project(
    pool: &PgPool,
    tenant_id: Uuid,
    database_id: Uuid,
    allowed_origins: &[String],
    max_rows_per_request: i32,
) -> Result<BaasProjectRow> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO baas_projects (id, tenant_id, database_id, allowed_origins, max_rows_per_request) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(database_id)
    .bind(allowed_origins)
    .bind(max_rows_per_request)
    .execute(pool)
    .await?;
    get_project_by_id(pool, id, Some(tenant_id))
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn update_project(
    pool: &PgPool,
    project_id: Uuid,
    status: &str,
    allowed_origins: &[String],
    max_rows_per_request: i32,
) -> Result<BaasProjectRow> {
    sqlx::query(
        "UPDATE baas_projects SET status = $2, allowed_origins = $3, max_rows_per_request = $4, \
         updated_at = now() WHERE id = $1",
    )
    .bind(project_id)
    .bind(status)
    .bind(allowed_origins)
    .bind(max_rows_per_request)
    .execute(pool)
    .await?;
    get_project_by_id(pool, project_id, None)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn delete_project(pool: &PgPool, project_id: Uuid) -> Result<bool> {
    let res = sqlx::query("DELETE FROM baas_projects WHERE id = $1")
        .bind(project_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_api_keys(pool: &PgPool, project_id: Uuid) -> Result<Vec<BaasApiKeyRow>> {
    let rows = sqlx::query(
        "SELECT id, project_id, name, role, key_prefix, revoked_at, created_at \
         FROM baas_api_keys WHERE project_id = $1 ORDER BY created_at DESC LIMIT 100",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(map_key).collect())
}

pub async fn create_api_key(
    pool: &PgPool,
    project_id: Uuid,
    name: &str,
    role: &str,
    key_prefix: &str,
    key_hash: &str,
) -> Result<BaasApiKeyRow> {
    let id = Uuid::new_v4();
    let row = sqlx::query(
        "INSERT INTO baas_api_keys (id, project_id, name, role, key_prefix, key_hash) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         RETURNING id, project_id, name, role, key_prefix, revoked_at, created_at",
    )
    .bind(id)
    .bind(project_id)
    .bind(name)
    .bind(role)
    .bind(key_prefix)
    .bind(key_hash)
    .fetch_one(pool)
    .await?;
    Ok(map_key(&row))
}

pub async fn revoke_api_key(pool: &PgPool, project_id: Uuid, key_id: Uuid) -> Result<bool> {
    let res = sqlx::query(
        "UPDATE baas_api_keys SET revoked_at = now() \
         WHERE id = $1 AND project_id = $2 AND revoked_at IS NULL",
    )
    .bind(key_id)
    .bind(project_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn verify_api_key(
    pool: &PgPool,
    project_id: Uuid,
    key_hash: &str,
) -> Result<Option<VerifiedBaasKey>> {
    let row = sqlx::query(
        "SELECT p.id, p.tenant_id, p.database_id, d.db_name, d.db_user, d.engine, \
         p.status, p.allowed_origins, p.max_rows_per_request, p.created_at, p.updated_at, \
         k.id AS key_id, k.role AS key_role \
         FROM baas_api_keys k \
         JOIN baas_projects p ON p.id = k.project_id \
         JOIN database_resources d ON d.id = p.database_id \
         WHERE k.project_id = $1 AND k.key_hash = $2 \
           AND k.revoked_at IS NULL AND p.status = 'active'",
    )
    .bind(project_id)
    .bind(key_hash)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| VerifiedBaasKey {
        project: map_project(&r),
        key_id: r.get("key_id"),
        role: r.get("key_role"),
    }))
}
