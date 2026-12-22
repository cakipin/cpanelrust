use crate::{
    agent_client,
    error::ApiError,
    session::AuthSession,
    sites::{
        ensure_site_access, filter_allowed_site_ids, load_authorized_site, require_admin,
        require_write, scope_tenant,
    },
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use domain::{
    host_sec::{
        validate_cron_command, validate_cron_schedule, validate_db_name, validate_firewall_rule,
        validate_ssh_pubkey,
    },
    Role,
};
use proto::v1::FirewallRuleMsg;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

// ---------- Databases ----------
#[derive(Deserialize)]
pub struct DbQuery {
    site_id: Option<Uuid>,
}

pub(crate) async fn load_authorized_database(
    pool: &db::PgPool,
    s: &AuthSession,
    db_id: Uuid,
    write: bool,
) -> Result<db::hosting::DbResourceRow, ApiError> {
    let scope = scope_tenant(s)?;
    let target = db::hosting::list_databases(pool, scope, None)
        .await?
        .into_iter()
        .find(|d| d.id == db_id)
        .ok_or(ApiError::BadRequest("db_not_found"))?;
    if write {
        require_write(s, target.tenant_id)?;
    }
    if let Some(allowed) = filter_allowed_site_ids(pool, s).await? {
        let ok = target.site_id.is_some_and(|sid| allowed.contains(&sid));
        if !ok {
            return Err(ApiError::Forbidden);
        }
    }
    Ok(target)
}

pub async fn list_databases(
    State(st): State<AppState>,
    s: AuthSession,
    Query(q): Query<DbQuery>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let allowed = filter_allowed_site_ids(&st.pool, &s).await?;
    let rows = db::hosting::list_databases(&st.pool, scope, q.site_id).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .filter(|d| {
            allowed
                .as_ref()
                .map_or(true, |set| d.site_id.is_some_and(|sid| set.contains(&sid)))
        })
        .map(|d| {
            json!({
                "id": d.id, "tenant_id": d.tenant_id, "site_id": d.site_id,
                "engine": d.engine, "db_name": d.db_name, "db_user": d.db_user,
                "status": d.status, "created_at": d.created_at
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateDbReq {
    tenant_id: Option<Uuid>,
    site_id: Option<Uuid>,
    engine: String,
    db_name: String,
    db_user: String,
    password: String,
}

pub async fn create_database(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateDbReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let tenant_id = match s.actor.role {
        Role::SystemAdmin => req
            .tenant_id
            .ok_or(ApiError::BadRequest("tenant_id_required"))?,
        _ => s.actor.tenant_id.ok_or(ApiError::Forbidden)?,
    };
    require_write(&s, tenant_id)?;
    if s.actor.role == Role::SiteManager {
        let Some(sid) = req.site_id else {
            return Err(ApiError::Forbidden);
        };
        ensure_site_access(&st.pool, &s, sid, tenant_id, true).await?;
    }

    if !matches!(req.engine.as_str(), "postgresql" | "mariadb") {
        return Err(ApiError::BadRequest("invalid_engine"));
    }
    let db_name = req.db_name.trim().to_lowercase();
    let db_user = req.db_user.trim().to_lowercase();
    validate_db_name(&db_name).map_err(|_| ApiError::BadRequest("invalid_db_name"))?;
    validate_db_name(&db_user).map_err(|_| ApiError::BadRequest("invalid_db_user"))?;
    if req.password.len() < 12 || req.password.len() > 128 {
        return Err(ApiError::BadRequest("invalid_password"));
    }

    let aad = tenant_id.to_string();
    let sealed = db::crypto::seal(&st.key, req.password.as_bytes(), "db_pass", Some(&aad))
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let id = db::hosting::create_database(
        &st.pool,
        db::hosting::NewDbResource {
            tenant_id,
            site_id: req.site_id,
            engine: &req.engine,
            db_name: &db_name,
            db_user: &db_user,
            ciphertext: &sealed.ciphertext,
            nonce: &sealed.nonce,
        },
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("db_exists")
        } else {
            ApiError::from(e)
        }
    })?;
    if let Err(err) = crate::agent_client::provision_database(
        st.cfg.agent_socket_path.clone(),
        req.engine.clone(),
        db_name.clone(),
        db_user.clone(),
        req.password.clone(),
    )
    .await
    {
        let _ = db::hosting::delete_database(&st.pool, id, Some(tenant_id)).await;
        return Err(ApiError::Internal(err));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(tenant_id),
        "database.create",
        Some(("db", &db_name)),
        "success",
        json!({}),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "db_name": db_name })),
    ))
}

pub async fn delete_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, true).await?;
    let scope = Some(target.tenant_id);
    crate::agent_client::drop_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
        target.db_user.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    if !db::hosting::delete_database(&st.pool, id, scope).await? {
        return Err(ApiError::BadRequest("db_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        scope,
        "database.delete",
        Some(("db", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn export_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, false).await?;
    let safe_name: String = target
        .db_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect();
    let filename = if safe_name.is_empty() {
        "database.sql".to_string()
    } else {
        format!("{safe_name}.sql")
    };
    let dump = agent_client::export_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    let disp = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| ApiError::BadRequest("invalid_db_name"))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/sql; charset=utf-8"),
            ),
            (header::CONTENT_DISPOSITION, disp),
        ],
        dump,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportDatabaseReq {
    sql: String,
}

pub(crate) async fn load_database_password(
    st: &AppState,
    target: &db::hosting::DbResourceRow,
) -> Result<String, ApiError> {
    let (ct, nonce_vec) =
        db::hosting::get_database_secret(&st.pool, target.id, Some(target.tenant_id))
            .await?
            .ok_or_else(|| ApiError::Internal("db_secret_missing".into()))?;
    let nonce: [u8; 12] = nonce_vec
        .try_into()
        .map_err(|_| ApiError::Internal("db_secret_nonce_invalid".into()))?;
    let aad = target.tenant_id.to_string();
    let plain = db::crypto::open(
        &st.key,
        &db::crypto::Sealed {
            ciphertext: ct,
            nonce,
        },
        "db_pass",
        Some(&aad),
    )
    .map_err(|e| ApiError::Internal(format!("dekripsi kredensial db gagal: {e}")))?;
    String::from_utf8(plain).map_err(|_| ApiError::Internal("db_secret_utf8_invalid".into()))
}

pub async fn import_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ImportDatabaseReq>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, true).await?;
    if req.sql.trim().is_empty() || req.sql.len() > 2 * 1024 * 1024 || req.sql.contains('\0') {
        return Err(ApiError::BadRequest("invalid_sql"));
    }
    let db_password = load_database_password(&st, &target).await?;
    let (bytes, message) = agent_client::import_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
        target.db_user.clone(),
        db_password,
        req.sql,
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(target.tenant_id),
        "database.import",
        Some(("db", &target.db_name)),
        "success",
        json!({ "bytes": bytes }),
    )
    .await?;
    Ok(Json(
        json!({ "ok": true, "bytes": bytes, "message": message }),
    ))
}

pub async fn inspect_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, false).await?;
    let (total_size_bytes, tables) = agent_client::inspect_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    let list: Vec<Value> = tables
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "rows": t.rows,
                "size_bytes": t.size_bytes,
                "engine": t.engine,
            })
        })
        .collect();
    Ok(Json(json!({
        "id": target.id,
        "engine": target.engine,
        "db_name": target.db_name,
        "db_user": target.db_user,
        "total_size_bytes": total_size_bytes,
        "table_count": list.len(),
        "tables": list,
    })))
}

pub async fn optimize_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, true).await?;
    let (tables_optimized, message) = agent_client::optimize_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(target.tenant_id),
        "database.optimize",
        Some(("db", &target.db_name)),
        "success",
        json!({ "tables_optimized": tables_optimized }),
    )
    .await?;
    Ok(Json(json!({
        "ok": true,
        "tables_optimized": tables_optimized,
        "message": message,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeDbPasswordReq {
    password: String,
}

pub async fn change_database_password(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ChangeDbPasswordReq>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, true).await?;
    if req.password.len() < 12 || req.password.len() > 128 {
        return Err(ApiError::BadRequest("invalid_password"));
    }
    let message = agent_client::change_database_password(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_user.clone(),
        req.password.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    let aad = target.tenant_id.to_string();
    let sealed = db::crypto::seal(&st.key, req.password.as_bytes(), "db_pass", Some(&aad))
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    db::hosting::update_database_secret(
        &st.pool,
        target.id,
        Some(target.tenant_id),
        &sealed.ciphertext,
        &sealed.nonce,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(target.tenant_id),
        "database.password",
        Some(("db", &target.db_name)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "message": message })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryDatabaseReq {
    sql: String,
    #[serde(default)]
    max_rows: Option<u32>,
}

pub async fn query_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<QueryDatabaseReq>,
) -> Result<Json<Value>, ApiError> {
    let target = load_authorized_database(&st.pool, &s, id, true).await?;
    let sql = req.sql.trim();
    if sql.is_empty() || sql.len() > 32 * 1024 || sql.contains('\0') {
        return Err(ApiError::BadRequest("invalid_sql"));
    }
    let max_rows = req.max_rows.unwrap_or(100).clamp(1, 100);
    let db_password = load_database_password(&st, &target).await?;
    let res = agent_client::query_database(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
        target.db_user.clone(),
        db_password,
        sql.to_string(),
        max_rows,
    )
    .await
    .map_err(ApiError::Internal)?;
    let preview: String = sql.chars().take(120).collect();
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(target.tenant_id),
        "database.query",
        Some(("db", &target.db_name)),
        "success",
        json!({ "rows": res.rows.len(), "elapsed_ms": res.elapsed_ms, "sql_preview": preview }),
    )
    .await?;
    let row_list: Vec<Vec<String>> = res.rows.into_iter().map(|r| r.values).collect();
    Ok(Json(json!({
        "columns": res.columns,
        "rows": row_list,
        "row_count": row_list.len(),
        "truncated": res.truncated,
        "elapsed_ms": res.elapsed_ms,
        "message": res.message,
    })))
}

// ---------- Cron Jobs ----------
pub async fn list_crons(
    State(st): State<AppState>,
    s: AuthSession,
    Path(site_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, site_id, false).await?;
    let rows = db::hosting::list_crons(&st.pool, site.id, Some(site.tenant_id)).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|c| json!({"id": c.id, "schedule": c.schedule, "command": c.command, "enabled": c.enabled, "created_at": c.created_at}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateCronReq {
    schedule: String,
    command: String,
}

pub async fn create_cron(
    State(st): State<AppState>,
    s: AuthSession,
    Path(site_id): Path<Uuid>,
    Json(req): Json<CreateCronReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let site = load_authorized_site(&st.pool, &s, site_id, true).await?;
    validate_cron_schedule(&req.schedule).map_err(|_| ApiError::BadRequest("invalid_schedule"))?;
    validate_cron_command(&req.command).map_err(|_| ApiError::BadRequest("invalid_command"))?;

    let id = db::hosting::create_cron(
        &st.pool,
        site.tenant_id,
        site.id,
        req.schedule.trim(),
        req.command.trim(),
    )
    .await?;
    let all = db::hosting::list_tenant_crons(&st.pool, site.tenant_id).await?;
    let pairs = all.into_iter().map(|c| (c.schedule, c.command)).collect();
    agent_client::sync_cron(st.cfg.agent_socket_path.clone(), site.tenant_name, pairs)
        .await
        .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "cron.create",
        Some(("site", &site.domain)),
        "success",
        json!({}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn delete_cron(
    State(st): State<AppState>,
    s: AuthSession,
    Path((site_id, cron_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, site_id, true).await?;
    if !db::hosting::delete_cron(&st.pool, cron_id, Some(site.tenant_id)).await? {
        return Err(ApiError::BadRequest("cron_not_found"));
    }
    let all = db::hosting::list_tenant_crons(&st.pool, site.tenant_id).await?;
    let pairs = all.into_iter().map(|c| (c.schedule, c.command)).collect();
    agent_client::sync_cron(st.cfg.agent_socket_path.clone(), site.tenant_name, pairs)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Firewall & SSH (Host Admin only) ----------
async fn sync_fw(st: &AppState) -> Result<(), ApiError> {
    let rows = db::hosting::list_firewall_rules(&st.pool).await?;
    let msgs = rows
        .into_iter()
        .map(|r| FirewallRuleMsg {
            action: r.action,
            protocol: r.protocol,
            port: r.port,
            source_cidr: r.source_cidr,
        })
        .collect();
    agent_client::sync_firewall_rules(st.cfg.agent_socket_path.clone(), msgs)
        .await
        .map_err(ApiError::Internal)
}

pub async fn list_firewall(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let rows = db::hosting::list_firewall_rules(&st.pool).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| json!({"id": r.id, "action": r.action, "protocol": r.protocol, "port": r.port, "source_cidr": r.source_cidr, "comment": r.comment, "is_protected": r.is_protected}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFwReq {
    action: String,
    protocol: String,
    port: i32,
    source_cidr: String,
    comment: Option<String>,
}

pub async fn create_firewall(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateFwReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_admin(&s)?;
    validate_firewall_rule(&req.action, &req.protocol, req.port, &req.source_cidr)
        .map_err(|_| ApiError::BadRequest("rejected_policy_anti_lockout"))?;
    let id = db::hosting::create_firewall_rule(
        &st.pool,
        &req.action,
        &req.protocol,
        req.port,
        req.source_cidr.trim(),
        req.comment.as_deref().unwrap_or("").trim(),
    )
    .await?;
    sync_fw(&st).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "firewall.create",
        Some(("port", &req.port.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn delete_firewall(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    if !db::hosting::delete_firewall_rule(&st.pool, id).await? {
        return Err(ApiError::BadRequest("protected_or_not_found"));
    }
    sync_fw(&st).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "firewall.delete",
        Some(("rule", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn reset_safe_firewall(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    db::hosting::reset_safe_firewall_rules(&st.pool).await?;
    sync_fw(&st).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "firewall.reset_safe",
        None,
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_ssh_keys(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let rows = db::hosting::list_ssh_keys(&st.pool).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|k| {
            json!({
                "id": k.id,
                "label": k.label,
                "fingerprint": k.fingerprint,
                "expires_at": k.expires_at,
                "created_at": k.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateSshKeyReq {
    label: String,
    public_key: String,
    #[serde(default)]
    ttl_hours: Option<i64>,
}

pub async fn create_ssh_key(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateSshKeyReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_admin(&s)?;
    let label = req.label.trim();
    let pubkey = req.public_key.trim();
    if label.is_empty() || label.len() > 64 {
        return Err(ApiError::BadRequest("invalid_label"));
    }
    let expires_at = match req.ttl_hours {
        None | Some(0) => None,
        Some(h) if (1..=8760).contains(&h) => Some(Utc::now() + chrono::Duration::hours(h)),
        Some(_) => return Err(ApiError::BadRequest("invalid_ttl_hours")),
    };
    validate_ssh_pubkey(pubkey).map_err(|_| ApiError::BadRequest("invalid_ssh_pubkey"))?;
    let fp = format!("SHA256:{}", hex::encode(Sha256::digest(pubkey.as_bytes())));

    let id = db::hosting::create_ssh_key(&st.pool, label, pubkey, &fp[..24], expires_at)
        .await
        .map_err(|_| ApiError::BadRequest("ssh_key_exists"))?;
    let keys = db::hosting::list_ssh_keys(&st.pool)
        .await?
        .into_iter()
        .map(|k| k.public_key)
        .collect();
    agent_client::sync_ssh_keys(st.cfg.agent_socket_path.clone(), keys)
        .await
        .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "ssh_key.create",
        Some(("ssh", label)),
        "success",
        json!({ "ttl_hours": req.ttl_hours, "expires_at": expires_at }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "fingerprint": &fp[..24], "expires_at": expires_at })),
    ))
}

pub async fn delete_ssh_key(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    if !db::hosting::delete_ssh_key(&st.pool, id).await? {
        return Err(ApiError::BadRequest("ssh_key_not_found"));
    }
    let keys = db::hosting::list_ssh_keys(&st.pool)
        .await?
        .into_iter()
        .map(|k| k.public_key)
        .collect();
    agent_client::sync_ssh_keys(st.cfg.agent_socket_path.clone(), keys)
        .await
        .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "ssh_key.delete",
        Some(("ssh", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}
