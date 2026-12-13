//! Alert Channels (SSRF Guard `SEC-T10`) & Scoped Personal Access Tokens (PAT).
use crate::{error::ApiError, session::AuthSession, state::AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{Duration, Utc};
use domain::{authorize, Action};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use uuid::Uuid;

fn require_host_admin(s: &AuthSession) -> Result<(), ApiError> {
    if authorize(&s.actor, Action::HostAdmin, None) {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

/// SSRF Guard (`SEC-T10`): wajib `https://` publik; menolak localhost, private IP, link-local, & metadata cloud.
pub fn validate_webhook_url(raw: &str) -> Result<(), &'static str> {
    let s = raw.trim();
    if s.len() > 512 || s.contains('\0') || s.chars().any(char::is_whitespace) {
        return Err("invalid_url");
    }
    let Some(rest) = s.strip_prefix("https://") else {
        return Err("https_required");
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("invalid_host");
    }
    let host_raw = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host = host_raw.to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err("ssrf_blocked");
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                if v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_multicast()
                    || v4.is_broadcast()
                {
                    return Err("ssrf_blocked");
                }
            }
            IpAddr::V6(v6) => {
                let seg0 = v6.segments()[0];
                let is_ula = (seg0 & 0xfe00) == 0xfc00;
                let is_link_local = (seg0 & 0xffc0) == 0xfe80;
                if v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || is_ula
                    || is_link_local
                {
                    return Err("ssrf_blocked");
                }
            }
        }
    } else if !host.contains('.') {
        return Err("ssrf_blocked");
    }
    Ok(())
}

// ---------- Alert Channels ----------
pub async fn list_alert_channels(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_alert_channels(&st.pool).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.name,
                "channel_type": c.channel_type,
                "enabled": c.enabled,
                "created_at": c.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAlertChannelReq {
    name: String,
    channel_type: String,
    target_url: String,
}

pub async fn create_alert_channel(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateAlertChannelReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_host_admin(&s)?;
    let name = req.name.trim();
    if !(2..=64).contains(&name.len()) {
        return Err(ApiError::BadRequest("invalid_name"));
    }
    if !matches!(
        req.channel_type.as_str(),
        "webhook" | "discord" | "slack" | "telegram"
    ) {
        return Err(ApiError::BadRequest("invalid_channel_type"));
    }
    validate_webhook_url(&req.target_url).map_err(ApiError::BadRequest)?;
    let sealed = db::crypto::seal(
        &st.key,
        req.target_url.trim().as_bytes(),
        "alert_channel",
        None,
    )
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let id = db::repo::create_alert_channel(
        &st.pool,
        name,
        &req.channel_type,
        &sealed.ciphertext,
        &sealed.nonce,
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") {
            ApiError::BadRequest("channel_exists")
        } else {
            ApiError::from(e)
        }
    })?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "alert.channel.create",
        Some(("alert_channel", name)),
        "success",
        json!({ "type": req.channel_type }),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn test_alert_channel(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let (name, channel_type, ct, nonce_vec) = db::repo::get_alert_channel_secret(&st.pool, id)
        .await?
        .ok_or(ApiError::BadRequest("channel_not_found"))?;
    let nonce: [u8; 12] = nonce_vec
        .try_into()
        .map_err(|_| ApiError::Internal("alert_channel_nonce_invalid".into()))?;
    let plain = db::crypto::open(
        &st.key,
        &db::crypto::Sealed {
            ciphertext: ct,
            nonce,
        },
        "alert_channel",
        None,
    )
    .map_err(|e| ApiError::Internal(format!("dekripsi alert channel gagal: {e}")))?;
    let url = String::from_utf8(plain)
        .map_err(|_| ApiError::Internal("alert_channel_utf8_invalid".into()))?;
    validate_webhook_url(&url).map_err(ApiError::BadRequest)?;

    let body = match channel_type.as_str() {
        "discord" => json!({ "content": format!("[CPanelRust] Test alert channel '{name}' berhasil tersambung.") }),
        "slack" | "telegram" => {
            json!({ "text": format!("[CPanelRust] Test alert channel '{name}' berhasil tersambung.") })
        }
        _ => json!({
            "event": "cpanelrust.alert.test",
            "channel": name,
            "timestamp": Utc::now().to_rfc3339(),
        }),
    }
    .to_string();

    let url_owned = url.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<u16, String> {
        let out = std::process::Command::new("curl")
            .args([
                "-sS",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--max-time",
                "8",
                "-X",
                "POST",
                "-H",
                "Content-Type: application/json",
                "--data-raw",
                &body,
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                &url_owned,
            ])
            .output()
            .map_err(|e| format!("curl gagal dijalankan: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "koneksi webhook gagal: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let code_str = String::from_utf8_lossy(&out.stdout);
        code_str
            .trim()
            .parse::<u16>()
            .map_err(|_| "kode HTTP webhook tidak valid".into())
    })
    .await
    .map_err(|e| ApiError::Internal(format!("join error: {e}")))?;

    let (ok, status_label, msg) = match res {
        Ok(code) if (200..300).contains(&code) => (
            true,
            "success",
            format!("Test alert terkirim ke '{name}' (HTTP {code})."),
        ),
        Ok(code) => (
            false,
            "failure",
            format!("Webhook '{name}' menolak test alert (HTTP {code})."),
        ),
        Err(err) => (
            false,
            "failure",
            format!("Gagal mengirim test alert ke '{name}': {err}"),
        ),
    };

    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "alert.channel.test",
        Some(("alert_channel", &name)),
        status_label,
        json!({ "type": channel_type, "ok": ok }),
    )
    .await?;
    Ok(Json(json!({ "ok": ok, "message": msg })))
}

pub async fn delete_alert_channel(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    if !db::repo::delete_alert_channel(&st.pool, id).await? {
        return Err(ApiError::BadRequest("channel_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "alert.channel.delete",
        Some(("alert_channel", &id.to_string())),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Scoped Personal Access Tokens (PAT) ----------
pub async fn list_api_tokens(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    let rows = db::repo::list_api_tokens(&st.pool, s.user_id).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|t| {
            json!({
                "id": t.id,
                "name": t.name,
                "token_prefix": t.token_prefix,
                "scopes": t.scopes,
                "expires_at": t.expires_at,
                "created_at": t.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateApiTokenReq {
    name: String,
    scopes: Vec<String>,
    expires_days: i64,
}

pub async fn create_api_token(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateApiTokenReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_host_admin(&s)?;
    let name = req.name.trim();
    if !(2..=64).contains(&name.len()) {
        return Err(ApiError::BadRequest("invalid_name"));
    }
    if !(1..=365).contains(&req.expires_days) {
        return Err(ApiError::BadRequest("invalid_expires_days"));
    }
    if req.scopes.is_empty() || req.scopes.len() > 8 {
        return Err(ApiError::BadRequest("invalid_scopes"));
    }
    for sc in &req.scopes {
        if !matches!(
            sc.as_str(),
            "read:sites" | "write:sites" | "read:backups" | "read:audit"
        ) {
            return Err(ApiError::BadRequest("invalid_scopes"));
        }
    }

    let raw_token = format!("cpr_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let prefix = raw_token.chars().take(12).collect::<String>();
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    let expires_at = Utc::now() + Duration::days(req.expires_days);

    let id = db::repo::create_api_token(
        &st.pool,
        s.user_id,
        name,
        &prefix,
        &hash,
        &req.scopes,
        expires_at,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "token.create",
        Some(("api_token", name)),
        "success",
        json!({ "prefix": prefix, "scopes": req.scopes }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "token": raw_token,
            "token_prefix": prefix,
            "expires_at": expires_at,
        })),
    ))
}

pub async fn revoke_api_token(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_host_admin(&s)?;
    if !db::repo::revoke_api_token(&st.pool, id, s.user_id).await? {
        return Err(ApiError::BadRequest("token_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "token.revoke",
        Some(("api_token", &id.to_string())),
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
    fn sec_t10_ssrf_guard_blocks_private_and_metadata_urls() {
        for bad in [
            "http://hooks.example.com/a",
            "https://localhost/hook",
            "https://127.0.0.1:8080/hook",
            "https://169.254.169.254/latest/meta-data",
            "https://10.0.0.1/internal",
            "https://192.168.1.1/admin",
            "https://[::1]/hook",
            "https://user:pass@hooks.example.com/a",
        ] {
            assert!(
                validate_webhook_url(bad).is_err(),
                "seharusnya ditolak: {bad}"
            );
        }
        assert!(validate_webhook_url("https://hooks.slack.com/services/T00/B00/XXX").is_ok());
        assert!(validate_webhook_url("https://discord.com/api/webhooks/123/abc").is_ok());
    }
}
