use crate::{agent_client, error::ApiError, session::AuthSession, state::AppState};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use domain::{authorize, Action};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

fn require_host_admin(s: &AuthSession) -> Result<(), ApiError> {
    if authorize(&s.actor, Action::HostAdmin, None) {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

pub async fn stats(State(st): State<AppState>, s: AuthSession) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let sock = st.cfg.agent_socket_path.clone();
    let (info_res, metrics_res) = tokio::join!(
        agent_client::get_agent_info(sock.clone()),
        agent_client::get_host_metrics(sock),
    );
    let info = info_res.map_err(ApiError::Internal)?;
    let m = metrics_res.map_err(ApiError::Internal)?;
    let disk_list: Vec<Value> = m
        .disks
        .into_iter()
        .map(|d| json!({"mount": d.mount, "total": d.total, "available": d.available}))
        .collect();
    Ok(Json(json!({
        "hostname": m.hostname,
        "os": m.os,
        "uptime_secs": m.uptime_secs,
        "cpu_percent": m.cpu_percent,
        "cpu_count": m.cpu_count,
        "mem_used": m.mem_used,
        "mem_total": m.mem_total,
        "load": [m.load_one, m.load_five, m.load_fifteen],
        "disks": disk_list,
        "agent_connected": true,
        "agent_version": info.version,
    })))
}

#[derive(Deserialize)]
pub struct StatsHistoryQuery {
    limit: Option<usize>,
}

pub async fn stats_history(
    State(st): State<AppState>,
    s: AuthSession,
    Query(q): Query<StatsHistoryQuery>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let limit = q
        .limit
        .unwrap_or(60)
        .clamp(1, crate::state::METRICS_HISTORY_CAPACITY);
    let buf = st.metrics_history.read().await;
    let skip = buf.len().saturating_sub(limit);
    let items: Vec<_> = buf.iter().skip(skip).cloned().collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct AuditQuery {
    before: Option<i64>,
    limit: Option<i64>,
}

pub async fn audit_list(
    State(st): State<AppState>,
    s: AuthSession,
    Query(q): Query<AuditQuery>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_audit(&st.pool, q.before, q.limit.unwrap_or(25)).await?;
    let next = rows.last().map(|r| r.id);
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "occurred_at": r.occurred_at,
                "actor_id": r.actor_id,
                "action": r.action,
                "target_type": r.target_type,
                "target_id": r.target_id,
                "outcome": r.outcome
            })
        })
        .collect();
    Ok(Json(json!({ "items": items, "next_before": next })))
}

#[derive(Deserialize)]
pub struct JobsQuery {
    limit: Option<i64>,
}

pub async fn jobs_list(
    State(st): State<AppState>,
    s: AuthSession,
    Query(q): Query<JobsQuery>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::jobs::list_jobs(&st.pool, s.actor.tenant_id, q.limit.unwrap_or(20)).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|j| {
            json!({
                "id": j.id,
                "operation_type": j.operation_type,
                "resource_type": j.resource_type,
                "resource_id": j.resource_id,
                "status": j.status,
                "attempt_count": j.attempt_count,
                "last_error": j.last_error,
                "created_at": j.created_at,
                "updated_at": j.updated_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn job_get(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let Some(j) = db::jobs::get_job(&st.pool, id, s.actor.tenant_id).await? else {
        return Err(ApiError::BadRequest("job_not_found"));
    };
    Ok(Json(json!({
        "id": j.id,
        "operation_type": j.operation_type,
        "resource_type": j.resource_type,
        "resource_id": j.resource_id,
        "status": j.status,
        "attempt_count": j.attempt_count,
        "max_attempts": j.max_attempts,
        "last_error": j.last_error,
        "correlation_id": j.correlation_id,
        "created_at": j.created_at,
        "updated_at": j.updated_at,
    })))
}
