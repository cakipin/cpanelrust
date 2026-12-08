use crate::{
    agent_client,
    error::ApiError,
    session::AuthSession,
    sites::{require_admin, require_write, scope_tenant},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use domain::{
    docker::{validate_container_action, validate_project_name},
    Role,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidateComposeReq {
    tenant_id: Option<Uuid>,
    compose_yaml: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployComposeReq {
    tenant_id: Option<Uuid>,
    project_name: String,
    compose_yaml: String,
}

pub async fn validate_compose(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<ValidateComposeReq>,
) -> Result<Json<Value>, ApiError> {
    let tenant_id = match s.actor.role {
        Role::SystemAdmin => req
            .tenant_id
            .ok_or(ApiError::BadRequest("tenant_id_required"))?,
        _ => s.actor.tenant_id.ok_or(ApiError::Forbidden)?,
    };
    require_write(&s, tenant_id)?;
    let tenant = db::sites::get_tenant(&st.pool, tenant_id)
        .await?
        .ok_or(ApiError::BadRequest("tenant_not_found"))?;
    let services = agent_client::validate_compose(
        st.cfg.agent_socket_path.clone(),
        tenant.name,
        req.compose_yaml,
    )
    .await
    .map_err(|_| ApiError::BadRequest("rejected_policy"))?;
    Ok(Json(json!({ "valid": true, "services": services })))
}

pub async fn list_projects(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let rows = db::docker::list_projects(&st.pool, scope).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id, "tenant_id": p.tenant_id, "tenant_name": p.tenant_name,
                "project_name": p.project_name, "compose_yaml": p.compose_yaml,
                "internal_network": p.internal_network, "status": p.status, "created_at": p.created_at
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn deploy_project(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<DeployComposeReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let tenant_id = match s.actor.role {
        Role::SystemAdmin => req
            .tenant_id
            .ok_or(ApiError::BadRequest("tenant_id_required"))?,
        _ => s.actor.tenant_id.ok_or(ApiError::Forbidden)?,
    };
    require_write(&s, tenant_id)?;
    let name = req.project_name.trim().to_lowercase();
    validate_project_name(&name).map_err(|_| ApiError::BadRequest("invalid_project_name"))?;
    let tenant = db::sites::get_tenant(&st.pool, tenant_id)
        .await?
        .ok_or(ApiError::BadRequest("tenant_not_found"))?;

    let cids = agent_client::deploy_compose(
        st.cfg.agent_socket_path.clone(),
        tenant.name.clone(),
        name.clone(),
        req.compose_yaml.clone(),
    )
    .await
    .map_err(|e| {
        if e.contains("REJECTED_POLICY") || e.contains("policy") || e.contains("YAML") {
            ApiError::BadRequest("rejected_policy")
        } else {
            ApiError::Internal(e)
        }
    })?;

    let net = format!("cr_net_{}", tenant.name);
    let pid = db::docker::upsert_project(
        &st.pool,
        tenant_id,
        &name,
        &req.compose_yaml,
        &net,
        "deployed",
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(tenant_id),
        "docker.compose.deploy",
        Some(("project", &name)),
        "success",
        json!({}),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": pid, "status": "deployed", "containers": cids })),
    ))
}

pub async fn delete_project(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    if !db::docker::delete_project(&st.pool, id, scope).await? {
        return Err(ApiError::BadRequest("project_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        scope,
        "docker.project.delete",
        Some(("project", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_containers(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let tenant_name = match scope {
        Some(tid) => db::sites::get_tenant(&st.pool, tid)
            .await?
            .map(|t| t.name)
            .unwrap_or_default(),
        None => String::new(),
    };
    let list =
        match agent_client::list_containers(st.cfg.agent_socket_path.clone(), tenant_name).await {
            Ok(v) => v,
            Err(msg)
                if msg.contains("Socket not found")
                    || msg.contains("docker.sock")
                    || msg.contains("No such file") =>
            {
                return Ok(Json(json!({
                    "items": [],
                    "docker_available": false,
                    "detail": "Docker daemon belum terpasang di host."
                })));
            }
            Err(e) => return Err(ApiError::Internal(e)),
        };
    let items: Vec<Value> = list
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id, "name": c.name, "image": c.image,
                "state": c.state, "status": c.status, "tenant": c.tenant, "project": c.project
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionReq {
    action: String,
}

pub async fn container_action(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<String>,
    Json(req): Json<ActionReq>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    validate_container_action(&req.action).map_err(|_| ApiError::BadRequest("invalid_action"))?;
    let tenant_name = match scope {
        Some(tid) => {
            require_write(&s, tid)?;
            db::sites::get_tenant(&st.pool, tid)
                .await?
                .map(|t| t.name)
                .unwrap_or_default()
        }
        None => {
            require_admin(&s)?;
            String::new()
        }
    };
    agent_client::container_action(
        st.cfg.agent_socket_path.clone(),
        id.clone(),
        req.action.clone(),
        tenant_name,
    )
    .await
    .map_err(|_| ApiError::BadRequest("rejected_policy"))?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        scope,
        "docker.container.action",
        Some(("container", &id)),
        "success",
        json!({"action": req.action}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Registries ----------
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRegistryReq {
    tenant_id: Option<Uuid>,
    name: String,
    registry_url: String,
    username: String,
    password: String,
}

pub async fn list_registries(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let rows = db::docker::list_registries(&st.pool, scope).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| json!({"id": r.id, "tenant_id": r.tenant_id, "name": r.name, "registry_url": r.registry_url, "username": r.username, "created_at": r.created_at}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_registry(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateRegistryReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let target_tenant = match s.actor.role {
        Role::SystemAdmin => req.tenant_id,
        _ => Some(s.actor.tenant_id.ok_or(ApiError::Forbidden)?),
    };
    if let Some(tid) = target_tenant {
        require_write(&s, tid)?;
    } else {
        require_admin(&s)?;
    }
    if req.name.trim().is_empty() || req.registry_url.trim().is_empty() || req.password.len() < 6 {
        return Err(ApiError::BadRequest("invalid_registry"));
    }
    let aad = target_tenant.map(|t| t.to_string());
    let sealed = db::crypto::seal(&st.key, req.password.as_bytes(), "registry", aad.as_deref())
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let id = db::docker::create_registry(
        &st.pool,
        target_tenant,
        req.name.trim(),
        req.registry_url.trim(),
        req.username.trim(),
        &sealed.ciphertext,
        &sealed.nonce,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        target_tenant,
        "docker.registry.create",
        Some(("registry", req.name.trim())),
        "success",
        json!({}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn delete_registry(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    if !db::docker::delete_registry(&st.pool, id, scope).await? {
        return Err(ApiError::BadRequest("registry_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        scope,
        "docker.registry.delete",
        Some(("registry", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}
