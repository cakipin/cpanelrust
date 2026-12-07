//! Persisted Job Engine (`REL-01..03`):
//! - Enqueue idempoten (`ON CONFLICT (idempotency_key) DO NOTHING`)
//! - Claim berbasis `FOR UPDATE SKIP LOCKED` + `resource_locks`
//! - Crash recovery untuk job `running` yang melewati `deadline_at`
use chrono::{DateTime, Utc};
use domain::{can_transition, JobStatus};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, sqlx::Error>;

#[derive(Debug, Clone)]
pub struct JobRow {
    pub id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub operation_type: String,
    pub resource_type: String,
    pub resource_id: String,
    pub idempotency_key: String,
    pub lock_key: String,
    pub status: String,
    pub attempt_count: i32,
    pub max_attempts: i32,
    pub last_error: Option<String>,
    pub correlation_id: String,
    pub deadline_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct NewJob<'a> {
    pub tenant_id: Option<Uuid>,
    pub actor_id: Option<Uuid>,
    pub operation_type: &'a str,
    pub resource_type: &'a str,
    pub resource_id: &'a str,
    pub idempotency_key: &'a str,
    pub lock_key: &'a str,
    pub correlation_id: &'a str,
    pub payload: serde_json::Value,
    pub ttl_secs: i32,
}

fn map_job(r: &sqlx::postgres::PgRow) -> JobRow {
    JobRow {
        id: r.get("id"),
        tenant_id: r.get("tenant_id"),
        operation_type: r.get("operation_type"),
        resource_type: r.get("resource_type"),
        resource_id: r.get("resource_id"),
        idempotency_key: r.get("idempotency_key"),
        lock_key: r.get("lock_key"),
        status: r.get("status"),
        attempt_count: r.get("attempt_count"),
        max_attempts: r.get("max_attempts"),
        last_error: r.get("last_error"),
        correlation_id: r.get("correlation_id"),
        deadline_at: r.get("deadline_at"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

/// Enqueue job secara idempoten. Mengembalikan `(job_id, created_new)`.
pub async fn enqueue_job(pool: &PgPool, new: NewJob<'_>) -> Result<(Uuid, bool)> {
    let id = Uuid::new_v4();
    let inserted: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO jobs (id, tenant_id, actor_id, operation_type, resource_type, resource_id, \
         idempotency_key, lock_key, payload, correlation_id, deadline_at) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10, now() + make_interval(secs => $11)) \
         ON CONFLICT (idempotency_key) DO NOTHING RETURNING id",
    )
    .bind(id)
    .bind(new.tenant_id)
    .bind(new.actor_id)
    .bind(new.operation_type)
    .bind(new.resource_type)
    .bind(new.resource_id)
    .bind(new.idempotency_key)
    .bind(new.lock_key)
    .bind(new.payload)
    .bind(new.correlation_id)
    .bind(new.ttl_secs.max(10))
    .fetch_optional(pool)
    .await?;

    if let Some(new_id) = inserted {
        return Ok((new_id, true));
    }
    let existing: Uuid = sqlx::query_scalar("SELECT id FROM jobs WHERE idempotency_key = $1")
        .bind(new.idempotency_key)
        .fetch_one(pool)
        .await?;
    Ok((existing, false))
}

/// Claim 1 job `queued` / `retry_wait` yang resource lock-nya sedang kosong.
pub async fn claim_next_job(pool: &PgPool) -> Result<Option<JobRow>> {
    let mut tx = pool.begin().await?;
    // Bersihkan lock yang sudah kedaluwarsa lebih dulu.
    sqlx::query("DELETE FROM resource_locks WHERE expires_at <= now()")
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query(
        "SELECT j.* FROM jobs j \
         WHERE j.status IN ('queued', 'retry_wait') \
           AND NOT EXISTS (SELECT 1 FROM resource_locks l WHERE l.lock_key = j.lock_key) \
         ORDER BY j.created_at ASC \
         FOR UPDATE SKIP LOCKED LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let job = map_job(&r);
    let next_attempt = job.attempt_count + 1;

    sqlx::query("INSERT INTO resource_locks (lock_key, job_id, expires_at) VALUES ($1,$2,$3)")
        .bind(&job.lock_key)
        .bind(job.id)
        .bind(job.deadline_at)
        .execute(&mut *tx)
        .await?;

    let updated = sqlx::query(
        "UPDATE jobs SET status = 'running', attempt_count = $2, updated_at = now() \
         WHERE id = $1 RETURNING *",
    )
    .bind(job.id)
    .bind(next_attempt)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO job_attempts (job_id, attempt_no, status) VALUES ($1,$2,'running')")
        .bind(job.id)
        .bind(next_attempt)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(Some(map_job(&updated)))
}

/// Selesaikan atau ubah status job dari `running`, lalu lepaskan `resource_locks`.
pub async fn complete_job(
    pool: &PgPool,
    job_id: Uuid,
    target: JobStatus,
    err_msg: Option<&str>,
) -> Result<bool> {
    if !can_transition(JobStatus::Running, target) {
        return Ok(false);
    }
    let mut tx = pool.begin().await?;
    let res = sqlx::query(
        "UPDATE jobs SET status = $2, last_error = $3, updated_at = now() \
         WHERE id = $1 AND status = 'running'",
    )
    .bind(job_id)
    .bind(target.as_str())
    .bind(err_msg)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("DELETE FROM resource_locks WHERE job_id = $1")
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE job_attempts SET status = $2, error_msg = $3, finished_at = now() \
         WHERE job_id = $1 AND finished_at IS NULL",
    )
    .bind(job_id)
    .bind(target.as_str())
    .bind(err_msg)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Crash recovery (`REL-03`): job `running` yang melewati `deadline_at` dipindahkan
/// ke `needs_reconciliation` dan lock-nya dilepas agar tidak macet permanen.
pub async fn recover_stale_jobs(pool: &PgPool) -> Result<u64> {
    let mut tx = pool.begin().await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE jobs SET status = 'needs_reconciliation', \
         last_error = COALESCE(last_error, 'deadline_exceeded_crash_recovery'), \
         updated_at = now() \
         WHERE status = 'running' AND deadline_at <= now() \
         RETURNING id",
    )
    .fetch_all(&mut *tx)
    .await?;

    if !ids.is_empty() {
        sqlx::query("DELETE FROM resource_locks WHERE job_id = ANY($1)")
            .bind(&ids)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE job_attempts SET status = 'needs_reconciliation', \
             error_msg = 'deadline_exceeded_crash_recovery', finished_at = now() \
             WHERE job_id = ANY($1) AND finished_at IS NULL",
        )
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(u64::try_from(ids.len()).unwrap_or(0))
}

pub async fn list_jobs(pool: &PgPool, tenant_id: Option<Uuid>, limit: i64) -> Result<Vec<JobRow>> {
    let rows = sqlx::query(
        "SELECT * FROM jobs WHERE ($1::uuid IS NULL OR tenant_id = $1) \
         ORDER BY created_at DESC LIMIT $2",
    )
    .bind(tenant_id)
    .bind(limit.clamp(1, 100))
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(map_job).collect())
}

pub async fn get_job(pool: &PgPool, id: Uuid, tenant_id: Option<Uuid>) -> Result<Option<JobRow>> {
    let row =
        sqlx::query("SELECT * FROM jobs WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)")
            .bind(id)
            .bind(tenant_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| map_job(&r)))
}
