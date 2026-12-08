//! Admin Area (Users & Roles, Instance & Service Control, Automated Backups).
//! Seluruh endpoint mewajibkan `SystemAdmin` + 2FA (`Action::HostAdmin`).
use crate::{agent_client, error::ApiError, session::AuthSession, state::AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use domain::{
    authorize,
    host_sec::validate_cron_schedule,
    site::validate_domain,
    user::{validate_password, validate_username},
    Action,
};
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

// ---------- Admin Users & Roles ----------
pub async fn list_users(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_users(&st.pool).await?;
    let all_assigns = db::repo::list_all_user_site_assignments(&st.pool).await?;
    let mut assign_map: std::collections::HashMap<Uuid, Vec<Uuid>> =
        std::collections::HashMap::new();
    for (uid, sid) in all_assigns {
        assign_map.entry(uid).or_default().push(sid);
    }
    let items: Vec<Value> = rows
        .into_iter()
        .map(|u| {
            let site_ids = assign_map.remove(&u.id).unwrap_or_default();
            json!({
                "id": u.id,
                "username": u.username,
                "status": u.status,
                "role": u.role,
                "tenant_id": u.tenant_id,
                "assigned_site_ids": site_ids,
                "created_at": u.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateUserReq {
    username: String,
    password: String,
    role: String,
    tenant_id: Option<Uuid>,
    #[serde(default)]
    assigned_site_ids: Option<Vec<Uuid>>,
}

pub async fn create_user(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateUserReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_host_admin(&s)?;
    let uname = req.username.trim().to_lowercase();
    validate_username(&uname).map_err(|_| ApiError::BadRequest("invalid_username"))?;
    validate_password(&req.password).map_err(|_| ApiError::BadRequest("invalid_password"))?;
    if !matches!(
        req.role.as_str(),
        "system_admin" | "tenant_admin" | "site_manager" | "tenant_member"
    ) {
        return Err(ApiError::BadRequest("invalid_role"));
    }
    let tenant_id = if req.role == "system_admin" {
        None
    } else {
        let Some(tid) = req.tenant_id else {
            return Err(ApiError::BadRequest("tenant_required"));
        };
        Some(tid)
    };
    let hash = db::password::hash_password(&req.password)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let id = db::repo::create_user(&st.pool, &uname, &hash, &req.role, tenant_id)
        .await
        .map_err(|e| {
            if e.to_string().contains("unique") {
                ApiError::BadRequest("user_exists")
            } else {
                ApiError::from(e)
            }
        })?;
    if matches!(req.role.as_str(), "site_manager" | "tenant_member") {
        if let Some(site_ids) = &req.assigned_site_ids {
            db::repo::set_user_site_assignments(&st.pool, id, site_ids).await?;
        }
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        tenant_id,
        "admin.user.create",
        Some(("user", &uname)),
        "success",
        json!({ "role": req.role, "assigned_sites": req.assigned_site_ids.as_ref().map(|v| v.len()).unwrap_or(0) }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "username": uname, "role": req.role })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateUserSitesReq {
    site_ids: Vec<Uuid>,
}

pub async fn update_user_sites(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUserSitesReq>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let users = db::repo::list_users(&st.pool).await?;
    let target = users
        .into_iter()
        .find(|u| u.id == id)
        .ok_or(ApiError::BadRequest("user_not_found"))?;
    db::repo::set_user_site_assignments(&st.pool, id, &req.site_ids).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        target.tenant_id,
        "admin.user.sites",
        Some(("user", &target.username)),
        "success",
        json!({ "count": req.site_ids.len() }),
    )
    .await?;
    Ok(Json(
        json!({ "ok": true, "assigned_site_ids": req.site_ids }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResetPasswordReq {
    password: String,
}

pub async fn update_user_password(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ResetPasswordReq>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    validate_password(&req.password).map_err(|_| ApiError::BadRequest("invalid_password"))?;
    let hash = db::password::hash_password(&req.password)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !db::repo::update_user_password(&st.pool, id, &hash).await? {
        return Err(ApiError::BadRequest("user_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "admin.user.password",
        Some(("user", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_user(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    if id == s.user_id {
        return Err(ApiError::BadRequest("cannot_delete_self"));
    }
    let users = db::repo::list_users(&st.pool).await?;
    let target = users
        .into_iter()
        .find(|u| u.id == id)
        .ok_or(ApiError::BadRequest("user_not_found"))?;
    if target.role == "system_admin" && db::repo::count_system_admins(&st.pool).await? <= 1 {
        return Err(ApiError::BadRequest("cannot_delete_last_admin"));
    }
    db::repo::delete_user_by_id(&st.pool, id).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "admin.user.delete",
        Some(("user", &target.username)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Instance & Service Control ----------
pub async fn get_instance(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let services = agent_client::list_services(st.cfg.agent_socket_path.clone())
        .await
        .map_err(ApiError::Internal)?;
    let kvs = db::repo::get_instance_settings(&st.pool).await?;
    let mut timezone = "Asia/Jakarta".to_string();
    let mut panel_domain = String::new();
    for (k, v) in kvs {
        if k == "timezone" {
            timezone = v;
        } else if k == "panel_domain" {
            panel_domain = v;
        }
    }
    let svc_list: Vec<Value> = services
        .into_iter()
        .map(|sv| json!({ "name": sv.name, "status": sv.status, "detail": sv.detail }))
        .collect();
    Ok(Json(json!({
        "timezone": timezone,
        "panel_domain": panel_domain,
        "services": svc_list,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateInstanceReq {
    timezone: String,
    #[serde(default)]
    panel_domain: String,
}

pub async fn update_instance_settings(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<UpdateInstanceReq>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let tz = req.timezone.trim();
    if tz.is_empty()
        || tz.len() > 64
        || !tz
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '+' | '-'))
    {
        return Err(ApiError::BadRequest("invalid_timezone"));
    }
    let dom = req.panel_domain.trim().to_lowercase();
    if !dom.is_empty() {
        validate_domain(&dom).map_err(|_| ApiError::BadRequest("invalid_domain"))?;
    }

    let mut ssl_issued = false;
    let mut message = "Pengaturan instance berhasil disimpan.".to_string();
    if !dom.is_empty() {
        match agent_client::configure_panel_domain(
            st.cfg.agent_socket_path.clone(),
            dom.clone(),
            format!("admin@{dom}"),
        )
        .await
        {
            Ok((issued, msg)) => {
                ssl_issued = issued;
                message = msg;
            }
            Err(e) => {
                db::repo::audit(
                    &st.pool,
                    Some(s.user_id),
                    None,
                    "admin.instance.settings",
                    Some(("instance", &dom)),
                    "failed",
                    json!({ "panel_domain": dom, "error": e }),
                )
                .await?;
                return Ok(Json(json!({
                    "ok": false,
                    "ssl_issued": false,
                    "panel_url": "",
                    "message": e,
                })));
            }
        }
    }

    db::repo::set_instance_setting(&st.pool, "timezone", tz).await?;
    db::repo::set_instance_setting(&st.pool, "panel_domain", &dom).await?;
    {
        let mut guard = st.dynamic_panel_origin.write().await;
        *guard = if dom.is_empty() {
            None
        } else {
            Some(format!("https://{dom}"))
        };
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "admin.instance.settings",
        Some(("instance", tz)),
        "success",
        json!({ "panel_domain": dom, "ssl_issued": ssl_issued }),
    )
    .await?;
    let panel_url = if dom.is_empty() {
        String::new()
    } else {
        format!("https://{dom}")
    };
    Ok(Json(json!({
        "ok": true,
        "ssl_issued": ssl_issued,
        "panel_url": panel_url,
        "message": message,
    })))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ServiceActionReq {
    #[serde(default)]
    action: Option<String>,
}

pub async fn restart_service(
    State(st): State<AppState>,
    s: AuthSession,
    Path(name): Path<String>,
    body: Option<Json<ServiceActionReq>>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    if !matches!(
        name.as_str(),
        "nginx"
            | "php-fpm"
            | "postgresql"
            | "mariadb"
            | "redis"
            | "docker"
            | "php5.6-fpm"
            | "php7.4-fpm"
            | "php8.0-fpm"
            | "php8.1-fpm"
            | "php8.2-fpm"
            | "php8.3-fpm"
            | "php8.4-fpm"
            | "php8.5-fpm"
    ) {
        return Err(ApiError::BadRequest("invalid_service"));
    }
    let action = body
        .and_then(|Json(b)| b.action)
        .unwrap_or_else(|| "restart".to_string());
    if !matches!(action.as_str(), "start" | "stop" | "restart") {
        return Err(ApiError::BadRequest("invalid_action"));
    }
    if action == "stop" && matches!(name.as_str(), "nginx" | "postgresql") {
        return Err(ApiError::BadRequest("critical_service_cannot_stop"));
    }
    let message = agent_client::restart_service(
        st.cfg.agent_socket_path.clone(),
        name.clone(),
        action.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        &format!("admin.service.{action}"),
        Some(("service", &name)),
        "success",
        json!({ "action": action }),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "message": message })))
}

pub async fn list_php_versions(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let list = agent_client::list_php_versions(st.cfg.agent_socket_path.clone())
        .await
        .map_err(ApiError::Internal)?;
    let items: Vec<Value> = list
        .into_iter()
        .map(|v| {
            json!({
                "version": v.version,
                "installed": v.installed,
                "service_status": v.service_status,
                "socket_path": v.socket_path,
                "eol": matches!(v.version.as_str(), "5.6" | "7.4" | "8.0"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn install_php_version(
    State(st): State<AppState>,
    s: AuthSession,
    Path(ver): Path<String>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    domain::site::validate_php_version(&ver)
        .map_err(|_| ApiError::BadRequest("invalid_php_version"))?;
    let message = agent_client::install_php_version(st.cfg.agent_socket_path.clone(), ver.clone())
        .await
        .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "admin.php.install",
        Some(("php", &ver)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(
        json!({ "ok": true, "version": ver, "message": message }),
    ))
}

// ---------- Automated Backups ----------
pub async fn list_backup_targets(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_backup_targets(&st.pool).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|t| {
            json!({
                "id": t.id,
                "name": t.name,
                "target_type": t.target_type,
                "endpoint": t.endpoint,
                "retention_days": t.retention_days,
                "schedule_cron": t.schedule_cron,
                "created_at": t.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateBackupTargetReq {
    name: String,
    target_type: String,
    endpoint: String,
    retention_days: i32,
    schedule_cron: String,
    #[serde(default)]
    credential: Option<String>,
}

pub async fn create_backup_target(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateBackupTargetReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_host_admin(&s)?;
    let name = req.name.trim();
    if !(2..=64).contains(&name.len()) {
        return Err(ApiError::BadRequest("invalid_name"));
    }
    if !matches!(req.target_type.as_str(), "local" | "s3" | "sftp") {
        return Err(ApiError::BadRequest("invalid_target_type"));
    }
    let endpoint = req.endpoint.trim();
    if endpoint.is_empty() || endpoint.len() > 256 || endpoint.contains('\0') {
        return Err(ApiError::BadRequest("invalid_endpoint"));
    }
    if !(1..=365).contains(&req.retention_days) {
        return Err(ApiError::BadRequest("invalid_retention"));
    }
    validate_cron_schedule(&req.schedule_cron)
        .map_err(|_| ApiError::BadRequest("invalid_schedule"))?;

    let sealed = if let Some(cred) = req.credential.as_deref().filter(|c| !c.trim().is_empty()) {
        Some(
            db::crypto::seal(&st.key, cred.as_bytes(), "backup_target", None)
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        )
    } else {
        None
    };
    let secret_ref = sealed
        .as_ref()
        .map(|sc| (sc.ciphertext.as_slice(), sc.nonce.as_slice()));
    let id = db::repo::create_backup_target(
        &st.pool,
        name,
        &req.target_type,
        endpoint,
        req.retention_days,
        req.schedule_cron.trim(),
        secret_ref,
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("target_exists")
        } else {
            ApiError::from(e)
        }
    })?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "backup.target.create",
        Some(("backup_target", name)),
        "success",
        json!({ "type": req.target_type }),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn update_backup_target(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateBackupTargetReq>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let name = req.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::BadRequest("invalid_target_name"));
    }
    if !matches!(req.target_type.as_str(), "local" | "s3" | "sftp") {
        return Err(ApiError::BadRequest("invalid_target_type"));
    }
    let endpoint = req.endpoint.trim();
    if endpoint.is_empty() || endpoint.len() > 256 || endpoint.contains('\0') {
        return Err(ApiError::BadRequest("invalid_endpoint"));
    }
    if !(1..=365).contains(&req.retention_days) {
        return Err(ApiError::BadRequest("invalid_retention"));
    }
    validate_cron_schedule(&req.schedule_cron)
        .map_err(|_| ApiError::BadRequest("invalid_schedule"))?;

    let sealed = if let Some(cred) = req.credential.as_deref().filter(|c| !c.trim().is_empty()) {
        Some(
            db::crypto::seal(&st.key, cred.as_bytes(), "backup_target", None)
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        )
    } else {
        None
    };
    let secret_ref = sealed
        .as_ref()
        .map(|sc| (sc.ciphertext.as_slice(), sc.nonce.as_slice()));
    let updated = db::repo::update_backup_target(
        &st.pool,
        id,
        name,
        &req.target_type,
        endpoint,
        req.retention_days,
        req.schedule_cron.trim(),
        secret_ref,
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("target_exists")
        } else {
            ApiError::from(e)
        }
    })?;
    if !updated {
        return Err(ApiError::BadRequest("target_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "backup.target.update",
        Some(("backup_target", name)),
        "success",
        json!({ "type": req.target_type, "credential_rotated": sealed.is_some() }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_backup_target(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    if !db::repo::delete_backup_target(&st.pool, id).await? {
        return Err(ApiError::BadRequest("target_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "backup.target.delete",
        Some(("backup_target", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_backup_runs(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_backup_runs(&st.pool, 100).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "target_id": r.target_id,
                "target_name": r.target_name,
                "status": r.status,
                "size_bytes": r.size_bytes,
                "sha256_manifest": r.sha256_manifest,
                "notes": r.notes,
                "created_at": r.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

static BACKUP_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Single-flight guard: hanya satu backup/restore boleh berjalan (host RAM kecil).
struct BackupGuard;

impl BackupGuard {
    fn acquire() -> Result<Self, ApiError> {
        use std::sync::atomic::Ordering;
        BACKUP_BUSY
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| BackupGuard)
            .map_err(|_| ApiError::Conflict("backup_or_restore_already_running"))
    }
}

impl Drop for BackupGuard {
    fn drop(&mut self) {
        BACKUP_BUSY.store(false, std::sync::atomic::Ordering::Release);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerBackupReq {
    target_id: Uuid,
}

pub async fn trigger_backup_run(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<TriggerBackupReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_host_admin(&s)?;
    let _backup_guard = BackupGuard::acquire()?;
    let targets = db::repo::list_backup_targets(&st.pool).await?;
    let target = targets
        .into_iter()
        .find(|t| t.id == req.target_id)
        .ok_or(ApiError::BadRequest("target_not_found"))?;

    let dbs = db::hosting::list_databases(&st.pool, None, None).await?;
    let mut mariadb_dbs = Vec::new();
    let mut postgres_dbs = Vec::new();
    for d in dbs {
        if d.engine == "mariadb" {
            mariadb_dbs.push(d.db_name);
        } else if d.engine == "postgresql" {
            postgres_dbs.push(d.db_name);
        }
    }

    let mut access_key_id = String::new();
    let mut secret_access_key = String::new();
    if let Some((ct, nonce)) = db::repo::get_backup_target_secret(&st.pool, target.id).await? {
        let nonce_arr: [u8; 12] = nonce
            .try_into()
            .map_err(|_| ApiError::Internal("backup secret nonce invalid".into()))?;
        let pt = db::crypto::open(
            &st.key,
            &db::crypto::Sealed {
                ciphertext: ct,
                nonce: nonce_arr,
            },
            "backup_target",
            None,
        )
        .map_err(|_| ApiError::Internal("dekripsi kredensial backup gagal".into()))?;
        let raw = String::from_utf8(pt).unwrap_or_default();
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            access_key_id = v
                .get("access_key_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            secret_access_key = v
                .get("secret_access_key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        } else if let Some((k, sec)) = raw.split_once(':') {
            access_key_id = k.trim().to_string();
            secret_access_key = sec.trim().to_string();
        } else {
            secret_access_key = raw.trim().to_string();
        }
    }

    let exec_res = agent_client::execute_backup(
        st.cfg.agent_socket_path.clone(),
        proto::v1::ExecuteBackupRequest {
            envelope: None,
            target_type: target.target_type.clone(),
            endpoint: target.endpoint.clone(),
            access_key_id,
            secret_access_key,
            retention_days: u32::try_from(target.retention_days).unwrap_or(7),
            mariadb_dbs,
            postgres_dbs,
        },
    )
    .await;

    match exec_res {
        Ok(resp) => {
            let size_bytes = i64::try_from(resp.size_bytes).unwrap_or(0);
            let run_id = db::repo::create_backup_run(
                &st.pool,
                target.id,
                "succeeded",
                size_bytes,
                &resp.sha256,
                &resp.message,
            )
            .await?;
            db::repo::audit(
                &st.pool,
                Some(s.user_id),
                None,
                "backup.run",
                Some(("backup_target", &target.name)),
                "success",
                json!({
                    "run_id": run_id,
                    "sha256": resp.sha256,
                    "size_bytes": size_bytes,
                    "archive": resp.archive_name,
                }),
            )
            .await?;
            Ok((
                StatusCode::CREATED,
                Json(json!({
                    "id": run_id,
                    "status": "succeeded",
                    "size_bytes": size_bytes,
                    "sha256_manifest": resp.sha256,
                    "archive_name": resp.archive_name,
                    "message": resp.message,
                })),
            ))
        }
        Err(err) => {
            let _ = db::repo::create_backup_run(&st.pool, target.id, "failed", 0, "", &err).await;
            let _ = db::repo::audit(
                &st.pool,
                Some(s.user_id),
                None,
                "backup.run",
                Some(("backup_target", &target.name)),
                "failure",
                json!({ "error": err }),
            )
            .await;
            Err(ApiError::Internal(err))
        }
    }
}

fn extract_archive_name(notes: &str) -> Option<String> {
    let start = notes.find("cpanelrust-backup-")?;
    let rest = &notes[start..];
    let end = rest.find(".tar.gz")?;
    let candidate = &rest[..end + ".tar.gz".len()];
    if candidate.len() <= 96
        && !candidate.contains("..")
        && !candidate.contains('/')
        && candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
    {
        Some(candidate.to_string())
    } else {
        None
    }
}

pub async fn delete_backup_run(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let deleted = db::repo::delete_backup_run(&st.pool, id).await?;
    if !deleted {
        return Err(ApiError::BadRequest("backup_run_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "backup.run.delete",
        Some(("backup_run", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn restore_backup_run(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let _backup_guard = BackupGuard::acquire()?;
    let run = db::repo::get_backup_run(&st.pool, id)
        .await?
        .ok_or(ApiError::BadRequest("backup_run_not_found"))?;
    if run.status != "succeeded" {
        return Err(ApiError::BadRequest(
            "only_succeeded_backup_can_be_restored",
        ));
    }
    let archive_name = extract_archive_name(&run.notes)
        .ok_or(ApiError::BadRequest("archive_name_not_found_in_run"))?;

    let targets = db::repo::list_backup_targets(&st.pool).await?;
    let target = targets
        .into_iter()
        .find(|t| t.id == run.target_id)
        .ok_or(ApiError::BadRequest("target_not_found"))?;

    let mut access_key_id = String::new();
    let mut secret_access_key = String::new();
    if let Some((ct, nonce)) = db::repo::get_backup_target_secret(&st.pool, target.id).await? {
        let nonce_arr: [u8; 12] = nonce
            .try_into()
            .map_err(|_| ApiError::Internal("backup secret nonce invalid".into()))?;
        let pt = db::crypto::open(
            &st.key,
            &db::crypto::Sealed {
                ciphertext: ct,
                nonce: nonce_arr,
            },
            "backup_target",
            None,
        )
        .map_err(|_| ApiError::Internal("dekripsi kredensial backup gagal".into()))?;
        let raw = String::from_utf8(pt).unwrap_or_default();
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            access_key_id = v
                .get("access_key_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            secret_access_key = v
                .get("secret_access_key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        } else if let Some((k, sec)) = raw.split_once(':') {
            access_key_id = k.trim().to_string();
            secret_access_key = sec.trim().to_string();
        } else {
            secret_access_key = raw.trim().to_string();
        }
    }

    let resp = agent_client::restore_backup(
        st.cfg.agent_socket_path.clone(),
        proto::v1::RestoreBackupRequest {
            envelope: None,
            target_type: target.target_type.clone(),
            endpoint: target.endpoint.clone(),
            access_key_id,
            secret_access_key,
            archive_name: archive_name.clone(),
            expected_sha256: run.sha256_manifest.clone(),
        },
    )
    .await;
    let resp = match resp {
        Ok(r) => r,
        Err(msg) => {
            let _ = db::repo::audit(
                &st.pool,
                Some(s.user_id),
                None,
                "backup.run.restore",
                Some(("backup_run", &id.to_string())),
                "failure",
                json!({ "target": target.name, "archive": archive_name, "error": msg }),
            )
            .await;
            return Ok(Json(json!({ "ok": false, "message": msg })));
        }
    };

    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "backup.run.restore",
        Some(("backup_run", &id.to_string())),
        "success",
        json!({
            "target": target.name,
            "archive": archive_name,
            "message": resp.message,
        }),
    )
    .await?;

    Ok(Json(json!({ "ok": true, "message": resp.message })))
}

#[cfg(test)]
mod backup_guard_tests {
    use super::*;

    #[test]
    fn single_flight_guard_blocks_second_and_releases_on_drop() {
        let first = BackupGuard::acquire().expect("first acquire");
        assert!(matches!(BackupGuard::acquire(), Err(ApiError::Conflict(_))));
        drop(first);
        assert!(BackupGuard::acquire().is_ok());
    }
}
