//! Endpoint REST kontrol runtime Node.js terisolasi (`panel-api`).
//! - RBAC: `load_authorized_site(..., require_write)` — anti-IDOR lintas tenant.
//! - Allowlist aksi ketat: `"start" | "restart" | "stop" | "install_deps"`.
//! - Seluruh eksekusi host didelegasikan ke `agentd` (`runtime_ops.rs`) tanpa shell SSH user site.

use crate::{
    agent_client, error::ApiError, session::AuthSession, sites::load_authorized_site,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeActionReq {
    pub action: String,
}

fn validate_action(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        "start" => Ok("start"),
        "restart" => Ok("restart"),
        "stop" => Ok("stop"),
        "install_deps" => Ok("install_deps"),
        _ => Err(ApiError::BadRequest("invalid_runtime_action")),
    }
}

pub async fn get_status(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    if site.runtime_type != "nodejs" {
        return Err(ApiError::BadRequest("runtime_not_nodejs"));
    }
    let port = site.proxy_port.unwrap_or(0).max(0) as u32;
    let resp = agent_client::site_runtime_status(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        site.doc_root.clone(),
        site.runtime_type.clone(),
        port,
    )
    .await
    .map_err(|_| ApiError::BadRequest("runtime_status_failed"))?;

    Ok(Json(json!({
        "site_id": site.id,
        "domain": site.domain,
        "runtime_type": site.runtime_type,
        "service_name": resp.service_name,
        "active_state": resp.active_state,
        "proxy_port": resp.proxy_port,
        "has_package_json": resp.has_package_json,
        "message": resp.message,
    })))
}

pub async fn run_action(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<RuntimeActionReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    if site.runtime_type != "nodejs" {
        return Err(ApiError::BadRequest("runtime_not_nodejs"));
    }
    let action = validate_action(&req.action)?;

    let res = agent_client::site_runtime_action(
        st.cfg.agent_socket_path.clone(),
        site.id.to_string(),
        site.domain.clone(),
        site.doc_root.clone(),
        site.runtime_type.clone(),
        action.to_string(),
    )
    .await;

    let audit_action = format!("site.runtime.{action}");
    match res {
        Ok(resp) => {
            let _ = db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(site.tenant_id),
                &audit_action,
                Some(("site", &site.domain)),
                "success",
                json!({ "active_state": resp.active_state }),
            )
            .await;
            Ok(Json(json!({
                "ok": true,
                "action": resp.action,
                "active_state": resp.active_state,
                "output": resp.output,
                "message": resp.message,
            })))
        }
        Err(err) => {
            let _ = db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(site.tenant_id),
                &audit_action,
                Some(("site", &site.domain)),
                "failed",
                json!({ "error": err }),
            )
            .await;
            Err(ApiError::BadRequest("runtime_action_failed"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_action;

    #[test]
    fn validates_runtime_action_enum() {
        assert_eq!(validate_action("start").unwrap(), "start");
        assert_eq!(validate_action("restart").unwrap(), "restart");
        assert_eq!(validate_action("stop").unwrap(), "stop");
        assert_eq!(validate_action("install_deps").unwrap(), "install_deps");
        assert!(validate_action("bash").is_err());
        assert!(validate_action("restart;id").is_err());
    }
}
