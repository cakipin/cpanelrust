use crate::{agent_client, error::ApiError, session::AuthSession, state::AppState};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use db::jobs::NewJob;
use domain::{
    authorize,
    site::{
        validate_domain, validate_php_version, validate_proxy_port, validate_tenant_name,
        PhpSettings, RuntimeType, SslMode,
    },
    Action, JobStatus, Role,
};
use proto::v1::ProvisionSiteRequest;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub(crate) fn scope_tenant(s: &AuthSession) -> Result<Option<Uuid>, ApiError> {
    if !authorize(&s.actor, Action::Read, s.actor.tenant_id) && s.actor.role != Role::SystemAdmin {
        return Err(ApiError::Forbidden);
    }
    match s.actor.role {
        Role::SystemAdmin => {
            if s.actor.mfa_verified {
                Ok(None)
            } else {
                Err(ApiError::Forbidden)
            }
        }
        Role::TenantAdmin | Role::SiteManager | Role::TenantMember => {
            Ok(Some(s.actor.tenant_id.ok_or(ApiError::Forbidden)?))
        }
        Role::Reseller => Err(ApiError::Forbidden),
    }
}

pub(crate) async fn filter_allowed_site_ids(
    pool: &db::PgPool,
    s: &AuthSession,
) -> Result<Option<std::collections::HashSet<Uuid>>, ApiError> {
    match s.actor.role {
        Role::SystemAdmin | Role::TenantAdmin => Ok(None),
        Role::SiteManager => {
            let ids = db::repo::list_user_site_ids(pool, s.user_id).await?;
            Ok(Some(ids.into_iter().collect()))
        }
        Role::TenantMember => {
            let ids = db::repo::list_user_site_ids(pool, s.user_id).await?;
            if ids.is_empty() {
                Ok(None)
            } else {
                Ok(Some(ids.into_iter().collect()))
            }
        }
        Role::Reseller => Err(ApiError::Forbidden),
    }
}

pub(crate) async fn ensure_site_access(
    pool: &db::PgPool,
    s: &AuthSession,
    site_id: Uuid,
    site_tenant_id: Uuid,
    write: bool,
) -> Result<(), ApiError> {
    if write {
        require_write(s, site_tenant_id)?;
    } else if !authorize(&s.actor, Action::Read, Some(site_tenant_id)) {
        return Err(ApiError::Forbidden);
    }
    match s.actor.role {
        Role::SystemAdmin | Role::TenantAdmin => Ok(()),
        Role::SiteManager => {
            if db::repo::user_has_site_access(pool, s.user_id, site_id).await? {
                Ok(())
            } else {
                Err(ApiError::Forbidden)
            }
        }
        Role::TenantMember => {
            let ids = db::repo::list_user_site_ids(pool, s.user_id).await?;
            if ids.is_empty() || ids.contains(&site_id) {
                Ok(())
            } else {
                Err(ApiError::Forbidden)
            }
        }
        Role::Reseller => Err(ApiError::Forbidden),
    }
}

pub(crate) async fn load_authorized_site(
    pool: &db::PgPool,
    s: &AuthSession,
    site_id: Uuid,
    write: bool,
) -> Result<db::sites::SiteRow, ApiError> {
    let scope = scope_tenant(s)?;
    let site = db::sites::get_site(pool, site_id, scope)
        .await?
        .ok_or(ApiError::BadRequest("site_not_found"))?;
    ensure_site_access(pool, s, site.id, site.tenant_id, write).await?;
    Ok(site)
}

pub(crate) fn require_write(s: &AuthSession, target_tenant: Uuid) -> Result<(), ApiError> {
    if authorize(&s.actor, Action::Write, Some(target_tenant)) {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

pub(crate) fn require_admin(s: &AuthSession) -> Result<(), ApiError> {
    if authorize(&s.actor, Action::HostAdmin, None) {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

// ---------- Tenants ----------
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateTenantReq {
    name: String,
}

pub async fn list_tenants(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let rows = db::sites::list_tenants(&st.pool, scope).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|t| json!({"id": t.id, "name": t.name, "status": t.status, "linux_uid": t.linux_uid, "created_at": t.created_at}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_tenant(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateTenantReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_admin(&s)?;
    let name = req.name.trim();
    validate_tenant_name(name).map_err(|_| ApiError::BadRequest("invalid_tenant_name"))?;
    let t = db::sites::create_tenant(&st.pool, name)
        .await
        .map_err(|e| {
            if e.to_string().contains("unique") {
                ApiError::BadRequest("tenant_exists")
            } else {
                ApiError::from(e)
            }
        })?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(t.id),
        "tenant.create",
        Some(("tenant", &t.id.to_string())),
        "success",
        json!({"name": t.name}),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"id": t.id, "name": t.name, "status": t.status, "linux_uid": t.linux_uid})),
    ))
}

// ---------- Sites ----------
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateSiteReq {
    tenant_id: Option<Uuid>,
    domain: String,
    runtime_type: String,
    php_version: Option<String>,
    proxy_port: Option<i32>,
    #[serde(default)]
    auto_install: bool,
    #[serde(default)]
    auto_cloudflare_dns: bool,
}

pub async fn list_sites(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let allowed = filter_allowed_site_ids(&st.pool, &s).await?;
    let rows = db::sites::list_sites(&st.pool, scope).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .filter(|r| allowed.as_ref().map_or(true, |set| set.contains(&r.id)))
        .map(|r| {
            json!({
                "id": r.id, "tenant_id": r.tenant_id, "tenant_name": r.tenant_name,
                "domain": r.domain, "doc_root": r.doc_root, "runtime_type": r.runtime_type,
                "php_version": r.php_version, "proxy_port": r.proxy_port,
                "ssl_mode": r.ssl_mode, "ssl_expires_at": r.ssl_expires_at,
                "status": r.status, "created_at": r.created_at
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_site(
    State(st): State<AppState>,
    s: AuthSession,
    headers: HeaderMap,
    Json(req): Json<CreateSiteReq>,
) -> Result<impl IntoResponse, ApiError> {
    if !matches!(s.actor.role, Role::SystemAdmin | Role::TenantAdmin) {
        return Err(ApiError::Forbidden);
    }
    let target_tenant = match s.actor.role {
        Role::SystemAdmin => req
            .tenant_id
            .ok_or(ApiError::BadRequest("tenant_id_required"))?,
        _ => s.actor.tenant_id.ok_or(ApiError::Forbidden)?,
    };
    require_write(&s, target_tenant)?;

    let domain = req.domain.trim().to_lowercase();
    validate_domain(&domain).map_err(|_| ApiError::BadRequest("invalid_domain"))?;
    let rt = RuntimeType::parse(&req.runtime_type)
        .map_err(|_| ApiError::BadRequest("invalid_runtime"))?;
    let php_ver = if rt.is_php_like() {
        let v = req.php_version.as_deref().unwrap_or("8.3");
        validate_php_version(v).map_err(|_| ApiError::BadRequest("invalid_php_version"))?;
        Some(v.to_string())
    } else {
        None
    };
    let proxy_port = if rt.uses_app_port() {
        let p = req
            .proxy_port
            .ok_or(ApiError::BadRequest("proxy_port_required"))?;
        validate_proxy_port(p).map_err(|_| ApiError::BadRequest("invalid_proxy_port"))?;
        Some(p)
    } else {
        None
    };

    let tenant = db::sites::get_tenant(&st.pool, target_tenant)
        .await?
        .ok_or(ApiError::BadRequest("tenant_not_found"))?;
    let doc_root = format!("/var/www/{}/{}/public", tenant.name, domain);

    let idem_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("site-create-{}-{}", domain, Uuid::new_v4()));

    let site_id = db::sites::create_site(
        &st.pool,
        target_tenant,
        &domain,
        &doc_root,
        rt.as_str(),
        php_ver.as_deref(),
        proxy_port,
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("domain_exists")
        } else {
            ApiError::from(e)
        }
    })?;

    let (job_id, _) = db::jobs::enqueue_job(
        &st.pool,
        NewJob {
            tenant_id: Some(target_tenant),
            actor_id: Some(s.user_id),
            operation_type: "site.provision",
            resource_type: "site",
            resource_id: &site_id.to_string(),
            idempotency_key: &idem_key,
            lock_key: &format!("site:{domain}"),
            correlation_id: &Uuid::new_v4().to_string(),
            payload: json!({"domain": domain, "runtime": rt.as_str()}),
            ttl_secs: 60,
        },
    )
    .await?;

    let _ = db::jobs::claim_next_job(&st.pool).await?;
    let rpc_res = agent_client::provision_site(
        st.cfg.agent_socket_path.clone(),
        ProvisionSiteRequest {
            envelope: None,
            tenant_name: tenant.name.clone(),
            domain: domain.clone(),
            doc_root: doc_root.clone(),
            runtime_type: rt.as_str().into(),
            php_version: php_ver.clone().unwrap_or_default(),
            proxy_port: proxy_port.unwrap_or(0),
            ssl_enabled: false,
            php_ini_values: Default::default(),
        },
    )
    .await;

    match rpc_res {
        Ok(resp) => {
            let _ = db::jobs::complete_job(&st.pool, job_id, JobStatus::Succeeded, None).await;
            let _ = db::sites::update_site_status(&st.pool, site_id, Some(target_tenant), "active")
                .await;
            db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(target_tenant),
                "site.provision",
                Some(("site", &domain)),
                "success",
                json!({"job_id": job_id}),
            )
            .await?;
            let install =
                crate::site_installer::after_create(&st, &s, req.auto_install, site_id).await;
            let cf_dns = if req.auto_cloudflare_dns {
                let server_ip =
                    std::env::var("PANEL_PUBLIC_IP").unwrap_or_else(|_| "139.190.105.108".into());
                crate::cloudflare::create_dns_a_record(&st, &domain, &server_ip).await
            } else {
                None
            };
            Ok((
                StatusCode::CREATED,
                Json(
                    json!({ "id": site_id, "job_id": job_id, "status": "active", "written_files": resp.written_files, "app_install": install, "cloudflare_dns": cf_dns }),
                ),
            ))
        }
        Err(err) => {
            let _ = db::jobs::complete_job(&st.pool, job_id, JobStatus::Failed, Some(&err)).await;
            let _ = db::sites::update_site_status(&st.pool, site_id, Some(target_tenant), "error")
                .await;
            db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(target_tenant),
                "site.provision",
                Some(("site", &domain)),
                "failure",
                json!({"job_id": job_id}),
            )
            .await?;
            Err(ApiError::Internal(err))
        }
    }
}

pub async fn delete_site(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    if !matches!(s.actor.role, Role::SystemAdmin | Role::TenantAdmin) {
        return Err(ApiError::Forbidden);
    }
    let scope = scope_tenant(&s)?;
    let site = db::sites::get_site(&st.pool, id, scope)
        .await?
        .ok_or(ApiError::BadRequest("site_not_found"))?;
    require_write(&s, site.tenant_id)?;

    agent_client::delete_site(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        site.php_version.clone().unwrap_or_default(),
    )
    .await
    .map_err(ApiError::Internal)?;

    db::sites::delete_site(&st.pool, site.id, Some(site.tenant_id)).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "site.delete",
        Some(("site", &site.domain)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- DNS Providers & SSL ----------
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateDnsReq {
    tenant_id: Option<Uuid>,
    name: String,
    api_token: String,
}

pub async fn list_dns_providers(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    let rows = db::sites::list_dns_providers(&st.pool, scope).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|d| json!({"id": d.id, "tenant_id": d.tenant_id, "provider_type": d.provider_type, "name": d.name, "status": d.status, "created_at": d.created_at}))
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_dns_provider(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateDnsReq>,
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
    let name = req.name.trim();
    let tok = req.api_token.trim();
    if name.is_empty() || name.len() > 64 || tok.len() < 10 {
        return Err(ApiError::BadRequest("invalid_dns_provider"));
    }
    let tenant_aad = target_tenant.map(|t| t.to_string());
    let sealed = db::crypto::seal(&st.key, tok.as_bytes(), "dns", tenant_aad.as_deref())
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let id = db::sites::create_dns_provider(
        &st.pool,
        target_tenant,
        "cloudflare",
        name,
        &sealed.ciphertext,
        &sealed.nonce,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        target_tenant,
        "dns_provider.create",
        Some(("dns", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "name": name, "provider_type": "cloudflare" })),
    ))
}

pub async fn delete_dns_provider(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let scope = scope_tenant(&s)?;
    if !db::sites::delete_dns_provider(&st.pool, id, scope).await? {
        return Err(ApiError::BadRequest("dns_provider_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        scope,
        "dns_provider.delete",
        Some(("dns", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueCertReq {
    ssl_mode: String,
    dns_provider_id: Option<Uuid>,
}

pub async fn issue_certificate(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<IssueCertReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;

    let mode =
        SslMode::parse(&req.ssl_mode).map_err(|_| ApiError::BadRequest("invalid_ssl_mode"))?;
    if mode == SslMode::None {
        return Err(ApiError::BadRequest("invalid_ssl_mode"));
    }

    let dns_token = if mode == SslMode::Dns01Wildcard {
        let pid = req
            .dns_provider_id
            .ok_or(ApiError::BadRequest("dns_provider_required"))?;
        let (t_id, ct, nonce_vec) =
            db::sites::get_dns_provider_secret(&st.pool, pid, Some(site.tenant_id))
                .await?
                .ok_or(ApiError::BadRequest("dns_provider_not_found"))?;
        let nonce: [u8; 12] = nonce_vec
            .try_into()
            .map_err(|_| ApiError::Internal("nonce".into()))?;
        let aad = t_id.map(|t| t.to_string());
        let pt = db::crypto::open(
            &st.key,
            &db::crypto::Sealed {
                ciphertext: ct,
                nonce,
            },
            "dns",
            aad.as_deref(),
        )
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        String::from_utf8(pt).map_err(|_| ApiError::Internal("utf8".into()))?
    } else {
        String::new()
    };

    let cert = agent_client::issue_certificate(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        mode.as_str().into(),
        dns_token,
    )
    .await
    .map_err(ApiError::Internal)?;

    let expires_at = Utc::now() + Duration::days(cert.expires_in_days);
    db::sites::update_site_ssl(
        &st.pool,
        site.id,
        Some(site.tenant_id),
        mode.as_str(),
        expires_at,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "ssl.issue",
        Some(("site", &site.domain)),
        "success",
        json!({"mode": mode.as_str()}),
    )
    .await?;
    Ok(Json(
        json!({ "ssl_mode": mode.as_str(), "ssl_expires_at": expires_at }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportCertReq {
    cert_pem: String,
    key_pem: String,
    #[serde(default)]
    chain_pem: String,
}

pub async fn import_certificate(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ImportCertReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let cert_t = req.cert_pem.trim();
    let key_t = req.key_pem.trim();
    if !cert_t.contains("-----BEGIN CERTIFICATE-----")
        || !key_t.contains("-----BEGIN ")
        || !key_t.contains("PRIVATE KEY-----")
    {
        return Err(ApiError::BadRequest("invalid_pem"));
    }
    let cert = agent_client::import_custom_certificate(
        st.cfg.agent_socket_path.clone(),
        site.domain.clone(),
        req.cert_pem,
        req.key_pem,
        req.chain_pem,
    )
    .await
    .map_err(ApiError::Internal)?;
    let expires_at = Utc::now() + Duration::days(cert.expires_in_days);
    db::sites::update_site_ssl(
        &st.pool,
        site.id,
        Some(site.tenant_id),
        SslMode::Custom.as_str(),
        expires_at,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "ssl.import",
        Some(("site", &site.domain)),
        "success",
        json!({"mode": "custom"}),
    )
    .await?;
    Ok(Json(
        json!({ "ssl_mode": "custom", "ssl_expires_at": expires_at }),
    ))
}

pub(crate) fn validate_site_doc_root(
    tenant_name: &str,
    domain: &str,
    raw: &str,
) -> Result<String, ApiError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty()
        || trimmed.len() > 240
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(ApiError::BadRequest("invalid_doc_root"));
    }
    let expected_base = format!("/var/www/{tenant_name}/{domain}");
    if trimmed != expected_base && !trimmed.starts_with(&format!("{expected_base}/")) {
        return Err(ApiError::BadRequest("invalid_doc_root"));
    }
    Ok(trimmed.to_string())
}

pub async fn get_site(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let r = load_authorized_site(&st.pool, &s, id, false).await?;
    let php_settings: PhpSettings =
        serde_json::from_value(r.php_settings.clone()).unwrap_or_default();
    Ok(Json(json!({
        "id": r.id, "tenant_id": r.tenant_id, "tenant_name": r.tenant_name,
        "domain": r.domain, "doc_root": r.doc_root, "runtime_type": r.runtime_type,
        "php_version": r.php_version, "proxy_port": r.proxy_port,
        "ssl_mode": r.ssl_mode, "ssl_expires_at": r.ssl_expires_at,
        "php_settings": php_settings, "status": r.status, "created_at": r.created_at
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSiteSettingsReq {
    doc_root: String,
    php_version: Option<String>,
    php_settings: Option<PhpSettings>,
}

pub async fn update_site_settings(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSiteSettingsReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let doc_root = validate_site_doc_root(&site.tenant_name, &site.domain, &req.doc_root)?;
    let php_ver = match &req.php_version {
        Some(v) => {
            validate_php_version(v).map_err(|_| ApiError::BadRequest("invalid_php_version"))?;
            Some(v.clone())
        }
        None => site.php_version.clone(),
    };
    let settings = req.php_settings.unwrap_or_default();
    let ini_pairs = settings
        .to_ini_pairs()
        .map_err(|_| ApiError::BadRequest("invalid_php_settings"))?;
    let ini_map: std::collections::HashMap<String, String> = ini_pairs.into_iter().collect();

    agent_client::provision_site(
        st.cfg.agent_socket_path.clone(),
        ProvisionSiteRequest {
            envelope: None,
            tenant_name: site.tenant_name.clone(),
            domain: site.domain.clone(),
            doc_root: doc_root.clone(),
            runtime_type: site.runtime_type.clone(),
            php_version: php_ver.clone().unwrap_or_default(),
            proxy_port: site.proxy_port.unwrap_or(0),
            ssl_enabled: site.ssl_mode != "none",
            php_ini_values: ini_map,
        },
    )
    .await
    .map_err(ApiError::Internal)?;

    let json_val =
        serde_json::to_value(&settings).map_err(|e| ApiError::Internal(e.to_string()))?;
    db::sites::update_site_settings(
        &st.pool,
        site.id,
        Some(site.tenant_id),
        &doc_root,
        php_ver.as_deref(),
        json_val,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "site.settings.update",
        Some(("site", &site.domain)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jails_site_doc_root_to_tenant_and_domain() {
        assert_eq!(
            validate_site_doc_root(
                "tes",
                "teswp.webmu.dev",
                "/var/www/tes/teswp.webmu.dev/public"
            )
            .unwrap(),
            "/var/www/tes/teswp.webmu.dev/public"
        );
        assert!(validate_site_doc_root(
            "demo",
            "demo.webmu.dev",
            "/var/www/tes/teswp.webmu.dev/public"
        )
        .is_err());
        assert!(validate_site_doc_root(
            "tes",
            "teswp.webmu.dev",
            "/var/www/tes/teswp.webmu.dev/../other"
        )
        .is_err());
    }
}
