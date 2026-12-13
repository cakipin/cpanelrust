//! Rate limit per-IP (fixed window) + security headers tambahan.
use crate::state::AppState;
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderName, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const LOGIN_LIMIT: u32 = 10;
const API_LIMIT: u32 = 300;
const MAX_ENTRIES: usize = 20_000;

type Buckets = Mutex<HashMap<(IpAddr, bool), (Instant, u32)>>;

fn buckets() -> &'static Buckets {
    static B: OnceLock<Buckets> = OnceLock::new();
    B.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Pure decision: kembalikan `Some(retry_after_secs)` bila melebihi batas.
pub fn check(
    map: &mut HashMap<(IpAddr, bool), (Instant, u32)>,
    ip: IpAddr,
    login: bool,
    now: Instant,
) -> Option<u64> {
    if map.len() > MAX_ENTRIES {
        map.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
    }
    let limit = if login { LOGIN_LIMIT } else { API_LIMIT };
    let e = map.entry((ip, login)).or_insert((now, 0));
    if now.duration_since(e.0) >= WINDOW {
        *e = (now, 0);
    }
    e.1 += 1;
    if e.1 > limit {
        Some(
            WINDOW
                .saturating_sub(now.duration_since(e.0))
                .as_secs()
                .max(1),
        )
    } else {
        None
    }
}

/// IP klien: header `X-Real-IP` hanya dipercaya bila peer adalah loopback (reverse proxy lokal).
fn client_ip(peer: SocketAddr, req: &Request) -> IpAddr {
    if peer.ip().is_loopback() {
        if let Some(ip) = req
            .headers()
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
        {
            return ip;
        }
    }
    peer.ip()
}

pub async fn rate_limit(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let ip = client_ip(peer, &req);
    let login = matches!(
        req.uri().path(),
        "/api/v1/auth/login" | "/api/v1/auth/totp/verify" | "/api/v1/auth/totp/enroll"
    );
    let verdict = {
        let mut map = buckets().lock().unwrap_or_else(|e| e.into_inner());
        check(&mut map, ip, login, Instant::now())
    };
    if let Some(retry) = verdict {
        let mut res = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "rate_limited" })),
        )
            .into_response();
        if let Ok(v) = HeaderValue::from_str(&retry.to_string()) {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return res;
    }
    next.run(req).await
}

pub async fn security_headers(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'; base-uri 'none'"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    if st.cfg.cookie_secure {
        h.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_bucket_blocks_after_limit_and_resets_after_window() {
        let mut m = HashMap::new();
        let ip: IpAddr = "203.0.113.9".parse().unwrap();
        let t0 = Instant::now();
        for _ in 0..LOGIN_LIMIT {
            assert!(check(&mut m, ip, true, t0).is_none());
        }
        assert!(check(&mut m, ip, true, t0).is_some());
        // bucket API terpisah dari login
        assert!(check(&mut m, ip, false, t0).is_none());
        // IP lain tidak terpengaruh
        let other: IpAddr = "203.0.113.10".parse().unwrap();
        assert!(check(&mut m, other, true, t0).is_none());
        // window baru
        assert!(check(&mut m, ip, true, t0 + WINDOW + Duration::from_secs(1)).is_none());
    }
}
