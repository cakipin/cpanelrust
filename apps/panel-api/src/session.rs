//! Sesi: cookie `rp_session` (hash SHA-256 di DB), CSRF diturunkan dari token sesi.
use crate::{error::ApiError, state::AppState};
use axum::{
    extract::{FromRequestParts, Request, State},
    http::{header, request::Parts, Method},
    middleware::Next,
    response::Response,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use domain::{Actor, Role};
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub const COOKIE: &str = "rp_session";

pub fn sha256(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

pub fn new_token() -> String {
    let mut b = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut b);
    B64.encode(b)
}

pub fn csrf_for(token: &str) -> String {
    B64.encode(sha256(format!("csrf|{token}").as_bytes()))
}

pub fn cookie_token(parts: &Parts) -> Option<String> {
    let raw = parts.headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';')
        .filter_map(|c| c.trim().strip_prefix("rp_session="))
        .next()
        .map(String::from)
}

pub struct AuthSession {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub actor: Actor,
    pub token: String,
}

impl FromRequestParts<AppState> for AuthSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let token = cookie_token(parts).ok_or(ApiError::Unauthorized)?;
        let row = db::repo::find_session(&st.pool, &sha256(token.as_bytes()))
            .await?
            .ok_or(ApiError::Unauthorized)?;
        let role = Role::parse(&row.role).ok_or(ApiError::Unauthorized)?;

        // CSRF wajib untuk method yang mengubah state.
        if !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
            let sent = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .ok_or(ApiError::Forbidden)?;
            let want = csrf_for(&token);
            if sent.as_bytes().ct_eq(want.as_bytes()).unwrap_u8() != 1 {
                return Err(ApiError::Forbidden);
            }
        }
        Ok(AuthSession {
            session_id: row.id,
            user_id: row.user_id,
            username: row.username,
            actor: Actor {
                user_id: row.user_id,
                role,
                tenant_id: row.tenant_id,
                mfa_verified: row.mfa_verified,
            },
            token,
        })
    }
}

/// Tolak request pengubah-state yang Origin-nya tidak ada / tidak diizinkan.
pub async fn origin_guard(
    State(st): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok());
        let dyn_origin = st.dynamic_panel_origin.read().await.clone();
        match origin {
            Some(o)
                if st.cfg.allowed_origins.iter().any(|a| a == o)
                    || dyn_origin.as_deref() == Some(o) => {}
            _ => {
                tracing::warn!(?origin, path = %req.uri().path(), "origin_guard menolak request");
                return Err(ApiError::Forbidden);
            }
        }
    }
    Ok(next.run(req).await)
}
