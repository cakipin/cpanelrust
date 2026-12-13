use crate::{
    error::ApiError,
    session::{self, AuthSession},
    state::AppState,
};
use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use domain::user::{validate_password, validate_username};
use serde::Deserialize;
use serde_json::json;
use std::{
    net::UdpSocket,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
use totp_rs::{Algorithm, TOTP};

const SESSION_HOURS: i32 = 8;

fn detect_server_ip() -> Option<String> {
    if let Ok(v) = std::env::var("PANEL_PUBLIC_IP") {
        let trimmed = v.trim();
        if !trimmed.is_empty() && trimmed.parse::<std::net::IpAddr>().is_ok() {
            return Some(trimmed.to_string());
        }
    }
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

pub(crate) fn server_ip() -> Option<&'static str> {
    static IP: OnceLock<Option<String>> = OnceLock::new();
    IP.get_or_init(detect_server_ip).as_deref()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginReq {
    username: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeReq {
    code: String,
}

fn cookie_header(st: &AppState, token: &str, max_age: i64) -> HeaderValue {
    let secure = if st.cfg.cookie_secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}",
        session::COOKIE
    ))
    .expect("cookie valid")
}

async fn mfa_state(
    st: &AppState,
    user_id: uuid::Uuid,
    role: &str,
) -> Result<&'static str, ApiError> {
    Ok(match db::repo::get_mfa(&st.pool, user_id).await? {
        Some(m) if m.enabled => "required",
        _ if role == "system_admin" => "enroll",
        _ => "none",
    })
}

pub async fn login(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginReq>,
) -> Result<Response, ApiError> {
    let client_ip = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from);
    if validate_username(&req.username).is_err() || validate_password(&req.password).is_err() {
        tracing::warn!(username = %req.username, "login ditolak: format username/password tidak valid");
        // Respons seragam agar tidak membocorkan aturan/keberadaan akun.
        let _ = db::password::verify_password(&req.password, db::password::dummy_hash());
        if let Some(ip) = client_ip {
            let st_bg = st.clone();
            tokio::spawn(async move {
                crate::security_suite::record_login_failure_and_autoban(&st_bg, &ip).await;
            });
        }
        return Err(ApiError::Unauthorized);
    }
    let user = db::repo::find_user_by_username(&st.pool, &req.username).await?;
    let Some(user) = user else {
        let _ = db::password::verify_password(&req.password, db::password::dummy_hash());
        db::repo::audit(
            &st.pool,
            None,
            None,
            "auth.login",
            None,
            "failure",
            json!({"reason":"unknown_user"}),
        )
        .await?;
        if let Some(ip) = client_ip {
            let st_bg = st.clone();
            tokio::spawn(async move {
                crate::security_suite::record_login_failure_and_autoban(&st_bg, &ip).await;
            });
        }
        return Err(ApiError::Unauthorized);
    };
    if user.locked_until.is_some_and(|t| t > chrono::Utc::now()) {
        db::repo::audit(
            &st.pool,
            Some(user.id),
            user.tenant_id,
            "auth.login",
            None,
            "denied",
            json!({"reason":"locked"}),
        )
        .await?;
        return Err(ApiError::TooMany);
    }
    let ok = db::password::verify_password(&req.password, &user.password_hash);
    if !ok || user.status != "active" || user.role.is_none() {
        db::repo::record_login_failure(&st.pool, user.id).await?;
        if let Some(ip) = client_ip {
            let st_bg = st.clone();
            tokio::spawn(async move {
                crate::security_suite::record_login_failure_and_autoban(&st_bg, &ip).await;
            });
        }
        db::repo::audit(
            &st.pool,
            Some(user.id),
            user.tenant_id,
            "auth.login",
            None,
            "failure",
            json!({"reason":"bad_credentials"}),
        )
        .await?;
        return Err(ApiError::Unauthorized);
    }
    db::repo::reset_login_failures(&st.pool, user.id).await?;

    let role = user.role.clone().unwrap_or_default();
    let token = session::new_token();
    let csrf = session::csrf_for(&token);
    db::repo::create_session(
        &st.pool,
        user.id,
        &session::sha256(token.as_bytes()),
        &session::sha256(csrf.as_bytes()),
        SESSION_HOURS,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(user.id),
        user.tenant_id,
        "auth.login",
        None,
        "success",
        json!({}),
    )
    .await?;

    let mfa = mfa_state(&st, user.id, &role).await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookie_header(&st, &token, i64::from(SESSION_HOURS) * 3600),
    );
    let body = json!({
        "csrf": csrf,
        "user": {"id": user.id, "username": user.username, "role": role},
        "mfa": mfa,
        "server_ip": server_ip(),
    });
    Ok((headers, Json(body)).into_response())
}

pub async fn logout(State(st): State<AppState>, s: AuthSession) -> Result<Response, ApiError> {
    db::repo::revoke_session(&st.pool, s.session_id).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        s.actor.tenant_id,
        "auth.logout",
        None,
        "success",
        json!({}),
    )
    .await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, cookie_header(&st, "", 0));
    Ok((headers, Json(json!({"ok": true}))).into_response())
}

pub async fn me(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mfa = if s.actor.mfa_verified {
        "verified"
    } else {
        mfa_state(&st, s.user_id, s.actor.role.as_str()).await?
    };
    Ok(Json(json!({
        "csrf": session::csrf_for(&s.token),
        "user": {"id": s.user_id, "username": s.username, "role": s.actor.role.as_str()},
        "mfa": mfa,
        "server_ip": server_ip(),
    })))
}

fn build_totp(secret: Vec<u8>, account: &str) -> Result<TOTP, ApiError> {
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret,
        Some("CPanelRust".into()),
        account.to_string(),
    )
    .map_err(|e| ApiError::Internal(e.to_string()))
}

pub async fn totp_enroll(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<serde_json::Value>, ApiError> {
    use rand::RngCore;
    let mut secret = vec![0u8; 20];
    rand::rngs::OsRng.fill_bytes(&mut secret);
    let totp = build_totp(secret.clone(), &s.username)?;
    let sealed = db::crypto::seal(&st.key, &secret, "totp", None)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !db::repo::create_pending_mfa(&st.pool, s.user_id, &sealed.ciphertext, &sealed.nonce).await?
    {
        return Err(ApiError::BadRequest("mfa_already_enabled"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        s.actor.tenant_id,
        "auth.totp.enroll",
        None,
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(
        json!({ "otpauth_url": totp.get_url(), "secret_base32": totp.get_secret_base32() }),
    ))
}

pub async fn totp_verify(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CodeReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if db::repo::is_user_locked(&st.pool, s.user_id).await? {
        let _ = db::repo::revoke_session(&st.pool, s.session_id).await;
        return Err(ApiError::TooMany);
    }
    if req.code.len() != 6 || !req.code.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError::BadRequest("invalid_code"));
    }
    let mfa = db::repo::get_mfa(&st.pool, s.user_id)
        .await?
        .ok_or(ApiError::BadRequest("no_mfa_factor"))?;
    let nonce: [u8; 12] = mfa
        .nonce
        .clone()
        .try_into()
        .map_err(|_| ApiError::Internal("nonce".into()))?;
    let secret = db::crypto::open(
        &st.key,
        &db::crypto::Sealed {
            ciphertext: mfa.ciphertext.clone(),
            nonce,
        },
        "totp",
        mfa.tenant_id.map(|t| t.to_string()).as_deref(),
    )
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let totp = build_totp(secret, &s.username)?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .as_secs();
    let base = i64::try_from(now / 30).unwrap_or(0);
    let mut matched = None;
    for off in [-1i64, 0, 1] {
        let step = base + off;
        let t = u64::try_from(step).unwrap_or(0) * 30;
        if totp.generate(t) == req.code {
            matched = Some(step);
        }
    }
    let ok = match matched {
        Some(step) => db::repo::use_mfa_step(&st.pool, mfa.id, step).await?,
        None => false,
    };
    if !ok {
        db::repo::record_login_failure(&st.pool, s.user_id).await?;
        let locked = db::repo::is_user_locked(&st.pool, s.user_id).await?;
        if locked {
            let _ = db::repo::revoke_session(&st.pool, s.session_id).await;
        }
        db::repo::audit(
            &st.pool,
            Some(s.user_id),
            s.actor.tenant_id,
            "auth.totp.verify",
            None,
            if locked { "denied" } else { "failure" },
            json!({ "locked": locked }),
        )
        .await?;
        return Err(if locked {
            ApiError::TooMany
        } else {
            ApiError::Unauthorized
        });
    }
    db::repo::reset_login_failures(&st.pool, s.user_id).await?;
    db::repo::set_session_mfa(&st.pool, s.session_id).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        s.actor.tenant_id,
        "auth.totp.verify",
        None,
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "mfa": "verified" })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_ip_is_none_or_valid_ip() {
        if let Some(ip) = server_ip() {
            let parsed: std::net::IpAddr = ip.parse().expect("server_ip must be a valid IP");
            assert!(!parsed.is_loopback());
            assert!(!parsed.is_unspecified());
        }
    }
}
