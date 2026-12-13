//! Site Security, SFTP Users, Raw Vhost (SystemAdmin + 2FA only), & Site Logs (`panel-api`).
//! Diekstrak dari `sites.rs` agar seluruh file tetap modular (< 1.000 baris).

use crate::{
    agent_client,
    error::ApiError,
    session::AuthSession,
    sites::{load_authorized_site, require_admin},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use domain::{
    host_sec::validate_rel_path,
    site::{validate_bot_pattern, validate_ip_or_cidr, validate_tenant_name},
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn get_site_security(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let val = db::sites::get_site_security(&st.pool, site.id, Some(site.tenant_id))
        .await?
        .ok_or(ApiError::BadRequest("site_not_found"))?;
    Ok(Json(json!({
        "basic_auth_enabled": val.get("basic_auth_enabled").and_then(Value::as_bool).unwrap_or(false),
        "basic_auth_user": val.get("basic_auth_user").and_then(Value::as_str).unwrap_or(""),
        "has_basic_auth_password": val.get("has_basic_auth_password").and_then(Value::as_bool).unwrap_or(false),
        "blocked_ips": val.get("blocked_ips").and_then(Value::as_array).cloned().unwrap_or_default(),
        "blocked_bots": val.get("blocked_bots").and_then(Value::as_array).cloned().unwrap_or_default(),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSiteSecurityReq {
    basic_auth_enabled: bool,
    #[serde(default)]
    basic_auth_user: String,
    #[serde(default)]
    basic_auth_password: Option<String>,
    #[serde(default)]
    blocked_ips: Vec<String>,
    #[serde(default)]
    blocked_bots: Vec<String>,
}

pub async fn update_site_security(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSiteSecurityReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;

    let ips: Vec<String> = req
        .blocked_ips
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let bots: Vec<String> = req
        .blocked_bots
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if ips.len() > 100 || bots.len() > 100 {
        return Err(ApiError::BadRequest("too_many_rules"));
    }
    for ip in &ips {
        validate_ip_or_cidr(ip).map_err(|_| ApiError::BadRequest("invalid_ip_or_cidr"))?;
    }
    for bot in &bots {
        validate_bot_pattern(bot).map_err(|_| ApiError::BadRequest("invalid_bot_pattern"))?;
    }

    let user = req.basic_auth_user.trim().to_string();
    let mut pw_hash = String::new();
    let prev = db::sites::get_site_security(&st.pool, site.id, Some(site.tenant_id))
        .await?
        .unwrap_or_else(|| json!({}));
    let mut has_pw = prev
        .get("has_basic_auth_password")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if req.basic_auth_enabled {
        if user.is_empty()
            || !user
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return Err(ApiError::BadRequest("invalid_basic_auth_user"));
        }
        if let Some(pw) = req.basic_auth_password.as_deref().filter(|p| !p.is_empty()) {
            if pw.len() < 6 {
                return Err(ApiError::BadRequest("password_too_short"));
            }
            pw_hash =
                db::password::hash_password(pw).map_err(|e| ApiError::Internal(e.to_string()))?;
            has_pw = true;
        } else if !has_pw {
            return Err(ApiError::BadRequest("basic_auth_password_required"));
        }
    } else {
        has_pw = false;
    }

    agent_client::sync_site_security(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        req.basic_auth_enabled,
        user.clone(),
        pw_hash,
        ips.clone(),
        bots.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;

    let stored = json!({
        "basic_auth_enabled": req.basic_auth_enabled,
        "basic_auth_user": user,
        "has_basic_auth_password": has_pw,
        "blocked_ips": ips,
        "blocked_bots": bots,
    });
    db::sites::update_site_security(&st.pool, site.id, Some(site.tenant_id), &stored).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "site.security.update",
        Some(("site", &site.domain)),
        "success",
        json!({ "basic_auth": req.basic_auth_enabled, "ips": ips.len(), "bots": bots.len() }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_ftp_users(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let rows = db::sites::list_ftp_users(&st.pool, site.id, Some(site.tenant_id)).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "username": r.username,
                "home_subpath": r.home_subpath,
                "status": r.status,
                "expires_at": r.expires_at,
                "created_at": r.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

fn default_sftp_ttl_hours() -> i64 {
    24
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFtpUserReq {
    username: String,
    #[serde(default)]
    home_subpath: String,
    password: String,
    #[serde(default = "default_sftp_ttl_hours")]
    ttl_hours: i64,
}

pub async fn create_ftp_user(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateFtpUserReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let uname = req.username.trim().to_lowercase();
    validate_tenant_name(&uname).map_err(|_| ApiError::BadRequest("invalid_username"))?;
    let sub = req.home_subpath.trim().trim_matches('/');
    if !sub.is_empty() {
        validate_rel_path(sub).map_err(|_| ApiError::BadRequest("invalid_path"))?;
    }
    if req.password.len() < 8 {
        return Err(ApiError::BadRequest("password_too_short"));
    }
    if !(1..=720).contains(&req.ttl_hours) {
        return Err(ApiError::BadRequest("invalid_ttl_hours"));
    }
    let home_dir = if sub.is_empty() {
        site.doc_root.clone()
    } else {
        format!("{}/{}", site.doc_root.trim_end_matches('/'), sub)
    };
    let expires_at = chrono::Utc::now() + chrono::Duration::hours(req.ttl_hours);

    let msg = agent_client::provision_sftp_user(
        st.cfg.agent_socket_path.clone(),
        uname.clone(),
        req.password.clone(),
        home_dir,
    )
    .await
    .map_err(|e| {
        if e.contains("reserved_system_username") {
            ApiError::BadRequest("reserved_system_username")
        } else {
            ApiError::Internal(e)
        }
    })?;

    let aad = site.tenant_id.to_string();
    let sealed = db::crypto::seal(&st.key, req.password.as_bytes(), "ftp_user", Some(&aad))
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let uid = db::sites::create_ftp_user(
        &st.pool,
        site.tenant_id,
        site.id,
        &uname,
        sub,
        &sealed.ciphertext,
        &sealed.nonce,
        Some(expires_at),
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("ftp_user_exists")
        } else {
            ApiError::from(e)
        }
    })?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "ftp_user.create",
        Some(("site", &uname)),
        "success",
        json!({ "ttl_hours": req.ttl_hours, "expires_at": expires_at }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": uid,
            "username": uname,
            "status": "active",
            "expires_at": expires_at,
            "message": msg,
        })),
    ))
}

pub async fn delete_ftp_user(
    State(st): State<AppState>,
    s: AuthSession,
    Path((site_id, ftp_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, site_id, true).await?;
    let Some(uname) =
        db::sites::delete_ftp_user(&st.pool, ftp_id, site.id, Some(site.tenant_id)).await?
    else {
        return Err(ApiError::BadRequest("ftp_user_not_found"));
    };
    if let Err(e) =
        agent_client::delete_sftp_user(st.cfg.agent_socket_path.clone(), uname.clone()).await
    {
        tracing::warn!(username = %uname, error = %e, "gagal hapus OS SFTP user (non-fatal)");
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "ftp_user.delete",
        Some(("site", &ftp_id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Raw Nginx Vhost hanya boleh dibaca/diubah oleh `SystemAdmin` + 2FA (mencegah eskalasi directive Nginx).
pub async fn get_site_vhost(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let content = agent_client::get_site_vhost(st.cfg.agent_socket_path.clone(), site.domain)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(json!({ "vhost": content })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateVhostReq {
    vhost: String,
}

pub async fn update_site_vhost(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateVhostReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    if req.vhost.trim().is_empty() || req.vhost.len() > 65_536 || req.vhost.contains('\0') {
        return Err(ApiError::BadRequest("invalid_vhost"));
    }
    agent_client::update_site_vhost(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        req.vhost,
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "site.vhost.update",
        Some(("site", &site.domain)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteLogsQuery {
    log_type: Option<String>,
    lines: Option<u32>,
}

pub async fn get_site_logs(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<SiteLogsQuery>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let log_type = q.log_type.unwrap_or_else(|| "nginx_error".to_string());
    if !matches!(
        log_type.as_str(),
        "nginx_access" | "nginx_error" | "php_fpm_error"
    ) {
        return Err(ApiError::BadRequest("invalid_log_type"));
    }
    let lines = q.lines.unwrap_or(200).clamp(1, 500);
    let (log_path, content) = agent_client::get_site_logs(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        log_type.clone(),
        lines,
    )
    .await
    .map_err(ApiError::Internal)?;
    Ok(Json(json!({
        "log_type": log_type,
        "log_path": log_path,
        "content": content,
        "lines": lines,
    })))
}
