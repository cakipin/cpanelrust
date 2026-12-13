//! Native Nginx WAF + IPS Auto-Ban + WireGuard VPN endpoints (`SystemAdmin` + 2FA only).
use crate::{
    agent_client, error::ApiError, session::AuthSession, sites::require_admin, state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use proto::v1::{SyncWafAndIpsRequest, VpnPeerMsg};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::IpAddr;
use uuid::Uuid;

async fn push_waf_to_agent(st: &AppState) -> Result<String, ApiError> {
    let cfg = db::security::get_waf_config(&st.pool).await?;
    let banned = db::security::list_banned_ips(&st.pool).await?;
    let ips: Vec<String> = banned.into_iter().map(|b| b.ip_cidr).collect();
    agent_client::sync_waf_and_ips(
        st.cfg.agent_socket_path.clone(),
        SyncWafAndIpsRequest {
            envelope: None,
            enabled: cfg.enabled,
            block_sqli: cfg.block_sqli,
            block_xss: cfg.block_xss,
            block_lfi: cfg.block_lfi,
            block_scanners: cfg.block_scanners,
            rate_limit_login: cfg.rate_limit_login,
            rate_limit_rpm: cfg.rate_limit_rpm as u32,
            banned_ips: ips,
        },
    )
    .await
    .map_err(ApiError::Internal)
}

pub async fn get_waf(State(st): State<AppState>, s: AuthSession) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let cfg = db::security::get_waf_config(&st.pool).await?;
    let banned = db::security::list_banned_ips(&st.pool).await?;
    let banned_json: Vec<Value> = banned
        .into_iter()
        .map(|b| {
            json!({
                "id": b.id,
                "ip_cidr": b.ip_cidr,
                "reason": b.reason,
                "source": b.source,
                "expires_at": b.expires_at,
                "created_at": b.created_at,
            })
        })
        .collect();
    Ok(Json(json!({
        "config": {
            "enabled": cfg.enabled,
            "block_sqli": cfg.block_sqli,
            "block_xss": cfg.block_xss,
            "block_lfi": cfg.block_lfi,
            "block_scanners": cfg.block_scanners,
            "rate_limit_login": cfg.rate_limit_login,
            "rate_limit_rpm": cfg.rate_limit_rpm,
            "updated_at": cfg.updated_at,
        },
        "banned_ips": banned_json,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateWafReq {
    enabled: bool,
    block_sqli: bool,
    block_xss: bool,
    block_lfi: bool,
    block_scanners: bool,
    rate_limit_login: bool,
    rate_limit_rpm: i32,
}

pub async fn update_waf(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<UpdateWafReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    if !(5..=600).contains(&req.rate_limit_rpm) {
        return Err(ApiError::BadRequest("invalid_rate_limit_rpm"));
    }
    let row = db::security::WafConfigRow {
        enabled: req.enabled,
        block_sqli: req.block_sqli,
        block_xss: req.block_xss,
        block_lfi: req.block_lfi,
        block_scanners: req.block_scanners,
        rate_limit_login: req.rate_limit_login,
        rate_limit_rpm: req.rate_limit_rpm,
        updated_at: Utc::now(),
    };
    db::security::update_waf_config(&st.pool, &row).await?;
    let msg = push_waf_to_agent(&st).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.waf.update",
        Some(("waf", "global")),
        "success",
        json!({ "enabled": req.enabled, "rpm": req.rate_limit_rpm }),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "message": msg })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BanIpReq {
    ip_cidr: String,
    #[serde(default)]
    reason: String,
}

pub async fn ban_ip(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<BanIpReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_admin(&s)?;
    let ip = req.ip_cidr.trim();
    let (ip_part, prefix_opt) = match ip.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (ip, None),
    };
    let parsed_ip = if ip.is_empty() || ip.len() > 64 || ip.contains(char::is_whitespace) {
        return Err(ApiError::BadRequest("invalid_ip_cidr"));
    } else {
        ip_part
            .parse::<IpAddr>()
            .map_err(|_| ApiError::BadRequest("invalid_ip_cidr"))?
    };
    if let Some(p_str) = prefix_opt {
        let prefix: u32 = p_str
            .parse()
            .map_err(|_| ApiError::BadRequest("invalid_ip_cidr"))?;
        let valid_range = match parsed_ip {
            IpAddr::V4(_) => (16..=32).contains(&prefix),
            IpAddr::V6(_) => (48..=128).contains(&prefix),
        };
        if !valid_range {
            return Err(ApiError::BadRequest("cidr_prefix_too_broad"));
        }
    }
    if !domain::host_sec::is_safe_public_ban_ip(parsed_ip) {
        return Err(ApiError::BadRequest("protected_or_cloudflare_ip"));
    }
    let reason = req.reason.trim();
    let id = db::security::ban_ip(&st.pool, ip, reason, "manual", None)
        .await
        .map_err(|e| {
            if e.to_string().contains("unique") {
                ApiError::BadRequest("ip_already_banned")
            } else {
                ApiError::from(e)
            }
        })?;
    let mut msg = push_waf_to_agent(&st).await?;
    if let Some(edge_msg) = crate::cloudflare::sync_ip_ban_to_edge(&st, ip, reason, true).await {
        msg = format!("{msg} · {edge_msg}");
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.ips.ban",
        Some(("ip", ip)),
        "success",
        json!({ "reason": reason }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "ip_cidr": ip, "message": msg })),
    ))
}

pub async fn unban_ip(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let Some(ip) = db::security::unban_ip(&st.pool, id).await? else {
        return Err(ApiError::BadRequest("ban_not_found"));
    };
    let mut msg = push_waf_to_agent(&st).await?;
    if let Some(edge_msg) = crate::cloudflare::sync_ip_ban_to_edge(&st, &ip, "", false).await {
        msg = format!("{msg} · {edge_msg}");
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.ips.unban",
        Some(("ip", &ip)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "message": msg })))
}

async fn vpn_peer_msgs(st: &AppState) -> Result<Vec<VpnPeerMsg>, ApiError> {
    let rows = db::security::list_vpn_peers(&st.pool).await?;
    Ok(rows
        .into_iter()
        .map(|p| VpnPeerMsg {
            name: p.name,
            public_key: p.public_key,
            allowed_ip: p.allowed_ip,
        })
        .collect())
}

pub async fn get_vpn(State(st): State<AppState>, s: AuthSession) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let status =
        agent_client::manage_vpn(st.cfg.agent_socket_path.clone(), "status".into(), vec![])
            .await
            .map_err(ApiError::Internal)?;
    let peers = db::security::list_vpn_peers(&st.pool).await?;
    let peers_json: Vec<Value> = peers
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "public_key": p.public_key,
                "allowed_ip": p.allowed_ip,
                "created_at": p.created_at,
            })
        })
        .collect();
    Ok(Json(json!({
        "status": {
            "installed": status.installed,
            "active": status.active,
            "interface_name": status.interface_name,
            "listen_port": status.listen_port,
            "subnet": status.subnet,
            "server_public_key": status.server_public_key,
            "active_peers": status.active_peers,
            "detail": status.detail,
        },
        "peers": peers_json,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleVpnReq {
    enable: bool,
}

pub async fn toggle_vpn(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<ToggleVpnReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let peers = vpn_peer_msgs(&st).await?;
    let action = if req.enable { "enable" } else { "disable" };
    let status = agent_client::manage_vpn(st.cfg.agent_socket_path.clone(), action.into(), peers)
        .await
        .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.vpn.toggle",
        Some(("vpn", "wg0")),
        "success",
        json!({ "enable": req.enable }),
    )
    .await?;
    Ok(Json(json!({
        "ok": true,
        "active": status.active,
        "server_public_key": status.server_public_key,
        "detail": status.detail,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateVpnPeerReq {
    name: String,
    #[serde(default)]
    endpoint_host: Option<String>,
}

pub async fn create_vpn_peer(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<CreateVpnPeerReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    require_admin(&s)?;
    let name = req.name.trim().to_lowercase();
    if name.is_empty()
        || name.len() > 32
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ApiError::BadRequest("invalid_peer_name"));
    }

    let existing = db::security::list_vpn_peers(&st.pool).await?;
    let used_octets: std::collections::HashSet<u8> = existing
        .iter()
        .filter_map(|p| {
            p.allowed_ip
                .strip_prefix("10.88.0.")
                .and_then(|s| s.split('/').next())
                .and_then(|n| n.parse::<u8>().ok())
        })
        .collect();
    let next_octet = (2u8..=250)
        .find(|n| !used_octets.contains(n))
        .ok_or(ApiError::BadRequest("vpn_subnet_full"))?;
    let allowed_ip = format!("10.88.0.{next_octet}/32");

    let kp = agent_client::manage_vpn(
        st.cfg.agent_socket_path.clone(),
        "gen_keypair".into(),
        vec![],
    )
    .await
    .map_err(ApiError::Internal)?;

    let id = db::security::create_vpn_peer(&st.pool, &name, &kp.generated_public_key, &allowed_ip)
        .await
        .map_err(|e| {
            if e.to_string().contains("unique") {
                ApiError::BadRequest("peer_already_exists")
            } else {
                ApiError::from(e)
            }
        })?;

    // Jika wg0 aktif, langsung sync peer baru ke host
    let all_peers = vpn_peer_msgs(&st).await?;
    let server_pub = if kp.active || !kp.server_public_key.is_empty() {
        let applied =
            agent_client::manage_vpn(st.cfg.agent_socket_path.clone(), "enable".into(), all_peers)
                .await
                .map_err(ApiError::Internal)?;
        applied.server_public_key
    } else {
        kp.server_public_key
    };

    let endpoint = req
        .endpoint_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("139.190.105.108");
    let client_config = format!(
        "[Interface]\n\
PrivateKey = {}\n\
Address = {allowed_ip}\n\
DNS = 1.1.1.1\n\n\
[Peer]\n\
PublicKey = {server_pub}\n\
Endpoint = {endpoint}:51820\n\
AllowedIPs = 10.88.0.0/24\n\
PersistentKeepalive = 25\n",
        kp.generated_private_key
    );

    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.vpn.peer.create",
        Some(("vpn_peer", &name)),
        "success",
        json!({ "allowed_ip": allowed_ip }),
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "name": name,
            "allowed_ip": allowed_ip,
            "public_key": kp.generated_public_key,
            "client_config": client_config,
        })),
    ))
}

pub async fn delete_vpn_peer(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let Some(name) = db::security::delete_vpn_peer(&st.pool, id).await? else {
        return Err(ApiError::BadRequest("peer_not_found"));
    };
    let status =
        agent_client::manage_vpn(st.cfg.agent_socket_path.clone(), "status".into(), vec![])
            .await
            .map_err(ApiError::Internal)?;
    if status.active {
        let peers = vpn_peer_msgs(&st).await?;
        let _ = agent_client::manage_vpn(st.cfg.agent_socket_path.clone(), "enable".into(), peers)
            .await;
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "security.vpn.peer.delete",
        Some(("vpn_peer", &name)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}
