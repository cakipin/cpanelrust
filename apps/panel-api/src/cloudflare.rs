//! Integrasi Cloudflare API v4 (AES-256-GCM Encrypted Token, Zero Exposure, Anti-SSRF).
//! Seluruh endpoint mewajibkan `SystemAdmin` + 2FA (`require_admin`).
use crate::{error::ApiError, session::AuthSession, sites::require_admin, state::AppState};
use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

pub fn validate_hex_id(raw: &str) -> Result<String, &'static str> {
    let s = raw.trim().to_ascii_lowercase();
    if s.len() != 32 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid_cloudflare_id");
    }
    Ok(s)
}

pub fn mask_id(raw: &str) -> String {
    let s = raw.trim();
    if s.len() <= 8 {
        if s.is_empty() {
            String::new()
        } else {
            "••••••••".into()
        }
    } else {
        format!("{}••••••••{}", &s[..4], &s[s.len() - 4..])
    }
}

/// Panggil Cloudflare API v4 secara aman:
/// - Host dikunci mutlak ke `https://api.cloudflare.com/client/v4` (Anti-SSRF)
/// - `Authorization: Bearer <token>` dikirim via `curl -K -` (stdin), TIDAK PERNAH masuk `ps aux` / `/proc/cmdline`!
async fn cf_request(
    method: &str,
    path: &str,
    token: &str,
    body: Option<&Value>,
) -> Result<Value, String> {
    if !path.starts_with('/') || path.contains("..") || path.contains(char::is_whitespace) {
        return Err("invalid_cf_path".into());
    }
    if domain::host_sec::validate_api_token_charset(token).is_err() {
        return Err("invalid_api_token".into());
    }
    let method = method.to_string();
    let url = format!("{CF_API_BASE}{path}");
    let token = token.to_string();
    let body_str = body.map(|b| b.to_string());

    let out = tokio::task::spawn_blocking(move || {
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "--max-time", "12", "-X", &method, "-K", "-"]);
        if let Some(b) = &body_str {
            cmd.args(["--data-raw", b]);
        }
        cmd.arg(&url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| format!("curl spawn gagal: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let cfg_lines = format!(
                "header = \"Authorization: Bearer {token}\"\nheader = \"Content-Type: application/json\"\n"
            );
            stdin
                .write_all(cfg_lines.as_bytes())
                .map_err(|e| format!("stdin write gagal: {e}"))?;
        }
        child
            .wait_with_output()
            .map_err(|e| format!("curl wait gagal: {e}"))
    })
    .await
    .map_err(|e| format!("join error: {e}"))??;
    if !out.status.success() {
        return Err("koneksi ke Cloudflare API gagal".into());
    }
    let parsed: Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| "respons Cloudflare bukan JSON valid".to_string())?;
    if parsed.get("success").and_then(Value::as_bool) != Some(true) {
        let err_msg = parsed
            .get("errors")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("Cloudflare API menolak permintaan");
        return Err(err_msg.to_string());
    }
    Ok(parsed)
}

async fn load_decrypted_creds(
    st: &AppState,
) -> Result<Option<(db::security::CloudflareConfigRow, String)>, ApiError> {
    let cfg = db::security::get_cloudflare_config(&st.pool).await?;
    if cfg.zone_id.is_empty() || cfg.token_secret_id.is_none() {
        return Ok(None);
    }
    let Some((ct, nonce)) = db::security::get_cloudflare_secret(&st.pool).await? else {
        return Ok(None);
    };
    let nonce_arr: [u8; 12] = nonce
        .try_into()
        .map_err(|_| ApiError::Internal("nonce length invalid".into()))?;
    let pt = db::crypto::open(
        &st.key,
        &db::crypto::Sealed {
            ciphertext: ct,
            nonce: nonce_arr,
        },
        "cloudflare_api_token",
        Some("cloudflare"),
    )
    .map_err(|_| ApiError::Internal("dekripsi token cloudflare gagal".into()))?;
    let tok = String::from_utf8(pt).map_err(|_| ApiError::Internal("token utf8 invalid".into()))?;
    Ok(Some((cfg, tok)))
}

// ---------- Admin Endpoints ----------

pub async fn get_config(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let cfg = db::security::get_cloudflare_config(&st.pool).await?;
    let has_token = cfg.token_secret_id.is_some();
    let configured = !cfg.zone_id.is_empty() && has_token;
    let security_level: Option<String> = if configured {
        if let Ok(Some((creds, token))) = load_decrypted_creds(&st).await {
            cf_request(
                "GET",
                &format!("/zones/{}/settings/security_level", creds.zone_id),
                &token,
                None,
            )
            .await
            .ok()
            .and_then(|v| {
                v.pointer("/result/value")
                    .and_then(Value::as_str)
                    .map(String::from)
            })
        } else {
            None
        }
    } else {
        None
    };
    Ok(Json(json!({
        "configured": configured,
        "has_token": has_token,
        "zone_id_masked": mask_id(&cfg.zone_id),
        "zone_name": cfg.zone_name,
        "account_id_masked": mask_id(&cfg.account_id),
        "sync_ips_to_edge": cfg.sync_ips_to_edge,
        "auto_dns_proxied": cfg.auto_dns_proxied,
        "security_level": security_level,
        "updated_at": cfg.updated_at,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateCloudflareReq {
    #[serde(default)]
    zone_id: Option<String>,
    #[serde(default)]
    zone_name: Option<String>,
    #[serde(default)]
    account_id: Option<String>,
    #[serde(default)]
    api_token: Option<String>,
    sync_ips_to_edge: bool,
    auto_dns_proxied: bool,
}

pub async fn update_config(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<UpdateCloudflareReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let existing = db::security::get_cloudflare_config(&st.pool).await?;

    let zone_id = match req
        .zone_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(z) => validate_hex_id(z).map_err(|_| ApiError::BadRequest("invalid_zone_id"))?,
        None => existing.zone_id.clone(),
    };
    let account_id = match req
        .account_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(a) => validate_hex_id(a).map_err(|_| ApiError::BadRequest("invalid_account_id"))?,
        None => existing.account_id.clone(),
    };
    let zone_name = req
        .zone_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_lowercase)
        .unwrap_or(existing.zone_name);

    let sealed_opt = match req
        .api_token
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(tok) => {
            domain::host_sec::validate_api_token_charset(tok)
                .map_err(|_| ApiError::BadRequest("invalid_api_token"))?;
            let sealed = db::crypto::seal(
                &st.key,
                tok.as_bytes(),
                "cloudflare_api_token",
                Some("cloudflare"),
            )
            .map_err(|e| ApiError::Internal(e.to_string()))?;
            Some(sealed)
        }
        None => None,
    };

    let saved = db::security::upsert_cloudflare_config(
        &st.pool,
        &zone_id,
        &zone_name,
        &account_id,
        sealed_opt
            .as_ref()
            .map(|s| (s.ciphertext.as_slice(), s.nonce.as_slice())),
        req.sync_ips_to_edge,
        req.auto_dns_proxied,
    )
    .await?;

    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "cloudflare.config.update",
        Some(("zone", &mask_id(&saved.zone_id))),
        "success",
        json!({
            "token_rotated": sealed_opt.is_some(),
            "sync_ips_to_edge": saved.sync_ips_to_edge,
            "auto_dns_proxied": saved.auto_dns_proxied,
        }),
    )
    .await?;

    Ok(Json(json!({
        "ok": true,
        "configured": !saved.zone_id.is_empty() && saved.token_secret_id.is_some(),
        "zone_id_masked": mask_id(&saved.zone_id),
        "account_id_masked": mask_id(&saved.account_id),
    })))
}

pub async fn test_connection(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let Some((cfg, token)) = load_decrypted_creds(&st).await? else {
        return Err(ApiError::BadRequest("cloudflare_not_configured"));
    };
    let resp = cf_request("GET", &format!("/zones/{}", cfg.zone_id), &token, None)
        .await
        .map_err(|e| ApiError::Internal(format!("Cloudflare test gagal: {e}")))?;
    let name = resp
        .pointer("/result/name")
        .and_then(Value::as_str)
        .unwrap_or(&cfg.zone_name)
        .to_string();
    let status = resp
        .pointer("/result/status")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let plan = resp
        .pointer("/result/plan/name")
        .and_then(Value::as_str)
        .unwrap_or("Free")
        .to_string();
    Ok(Json(json!({
        "ok": true,
        "zone_name": name,
        "status": status,
        "plan": plan,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecurityLevelReq {
    level: String,
}

pub async fn set_security_level(
    State(st): State<AppState>,
    s: AuthSession,
    Json(req): Json<SecurityLevelReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    if !matches!(
        req.level.as_str(),
        "under_attack" | "high" | "medium" | "low" | "essentially_off"
    ) {
        return Err(ApiError::BadRequest("invalid_security_level"));
    }
    let Some((cfg, token)) = load_decrypted_creds(&st).await? else {
        return Err(ApiError::BadRequest("cloudflare_not_configured"));
    };
    cf_request(
        "PATCH",
        &format!("/zones/{}/settings/security_level", cfg.zone_id),
        &token,
        Some(&json!({ "value": req.level })),
    )
    .await
    .map_err(|e| ApiError::Internal(format!("Cloudflare security_level gagal: {e}")))?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "cloudflare.security_level",
        Some(("zone", &mask_id(&cfg.zone_id))),
        "success",
        json!({ "level": req.level }),
    )
    .await?;
    Ok(Json(json!({
        "ok": true,
        "level": req.level,
        "message": format!("Cloudflare Security Level diubah ke {}", req.level),
    })))
}

pub async fn purge_cache(
    State(st): State<AppState>,
    s: AuthSession,
) -> Result<Json<Value>, ApiError> {
    require_admin(&s)?;
    let Some((cfg, token)) = load_decrypted_creds(&st).await? else {
        return Err(ApiError::BadRequest("cloudflare_not_configured"));
    };
    cf_request(
        "POST",
        &format!("/zones/{}/purge_cache", cfg.zone_id),
        &token,
        Some(&json!({ "purge_everything": true })),
    )
    .await
    .map_err(|e| ApiError::Internal(format!("Cloudflare purge_cache gagal: {e}")))?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        None,
        "cloudflare.purge_cache",
        Some(("zone", &mask_id(&cfg.zone_id))),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({
        "ok": true,
        "message": "Cache Cloudflare Edge berhasil dibersihkan.",
    })))
}

// ---------- Internal Fail-Safe Hooks ----------

/// Sinkronkan IPS Ban/Unban ke Cloudflare Edge IP Access Rules (non-blocking, fail-safe).
pub async fn sync_ip_ban_to_edge(
    st: &AppState,
    ip: &str,
    reason: &str,
    block: bool,
) -> Option<String> {
    let Ok(Some((cfg, token))) = load_decrypted_creds(st).await else {
        return None;
    };
    if !cfg.sync_ips_to_edge {
        return None;
    }
    let clean_ip = ip.split('/').next().unwrap_or(ip).trim();
    let target = if clean_ip.contains(':') { "ip6" } else { "ip" };
    if block {
        let body = json!({
            "mode": "block",
            "configuration": { "target": target, "value": clean_ip },
            "notes": format!("CPanelRust IPS: {}", if reason.is_empty() { "blocked" } else { reason }),
        });
        match cf_request(
            "POST",
            &format!("/zones/{}/firewall/access_rules/rules", cfg.zone_id),
            &token,
            Some(&body),
        )
        .await
        {
            Ok(_) => Some("Cloudflare Edge: IP diblokir".into()),
            Err(e) => Some(format!("Cloudflare Edge warning: {e}")),
        }
    } else {
        let list_path = format!(
            "/zones/{}/firewall/access_rules/rules?configuration.value={clean_ip}&mode=block",
            cfg.zone_id
        );
        if let Ok(resp) = cf_request("GET", &list_path, &token, None).await {
            if let Some(arr) = resp.get("result").and_then(Value::as_array) {
                for rule in arr {
                    if let Some(rid) = rule.get("id").and_then(Value::as_str) {
                        if rid.chars().all(|c| c.is_ascii_alphanumeric()) {
                            let _ = cf_request(
                                "DELETE",
                                &format!(
                                    "/zones/{}/firewall/access_rules/rules/{rid}",
                                    cfg.zone_id
                                ),
                                &token,
                                None,
                            )
                            .await;
                        }
                    }
                }
            }
            Some("Cloudflare Edge: IP dicabut".into())
        } else {
            None
        }
    }
}

/// Buat DNS A-Record otomatis di Cloudflare saat `+ Tambah Site`.
pub async fn create_dns_a_record(st: &AppState, domain: &str, ip: &str) -> Option<String> {
    let Ok(Some((cfg, token))) = load_decrypted_creds(st).await else {
        return None;
    };
    let body = json!({
        "type": "A",
        "name": domain,
        "content": ip,
        "ttl": 1,
        "proxied": cfg.auto_dns_proxied,
    });
    match cf_request(
        "POST",
        &format!("/zones/{}/dns_records", cfg.zone_id),
        &token,
        Some(&body),
    )
    .await
    {
        Ok(_) => Some(format!(
            "Cloudflare A-Record dibuat ({domain} -> {ip}, proxy={})",
            cfg.auto_dns_proxied
        )),
        Err(e) => Some(format!("Cloudflare DNS warning: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_32_hex_cloudflare_ids() {
        assert!(validate_hex_id("0123456789abcdef0123456789abcdef").is_ok());
        assert!(validate_hex_id("0123456789ABCDEF0123456789ABCDEF").is_ok());
        assert!(validate_hex_id("short").is_err());
        assert!(validate_hex_id("0123456789abcdef0123456789abcd/../").is_err());
    }

    #[test]
    fn masks_ids_safely_without_leaking_middle() {
        assert_eq!(
            mask_id("0123456789abcdef0123456789abcdef"),
            "0123••••••••cdef"
        );
        assert_eq!(mask_id(""), "");
    }
}
