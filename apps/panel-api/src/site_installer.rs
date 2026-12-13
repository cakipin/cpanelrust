//! 1-Click App Installer & Auto-DB Provisioner (`panel-api`).
//! Terpisah dari `sites.rs` untuk menjaga modularitas < 1000 baris/file.

use crate::{
    agent_client, error::ApiError, session::AuthSession, sites::load_authorized_site,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use proto::v1::InstallSiteAppRequest;
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    process::Command,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallAppReq {
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub overwrite: Option<bool>,
    #[serde(default)]
    pub auto_create_db: Option<bool>,
    #[serde(default)]
    pub run_post_install: Option<bool>,
}

fn generate_db_password(len: usize) -> String {
    const CHARSET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^*()-_=+";
    let mut out = String::with_capacity(len);
    let mut buf = [0u8; 1];
    let limit = (256 / CHARSET.len()) * CHARSET.len();
    while out.len() < len {
        OsRng.fill_bytes(&mut buf);
        let v = buf[0] as usize;
        if v < limit {
            out.push(CHARSET[v % CHARSET.len()] as char);
        }
    }
    out
}

fn slug_for_db(domain: &str) -> String {
    let mut s: String = domain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if s.len() > 16 {
        s.truncate(16);
    }
    s.trim_matches('_').to_string()
}

pub struct RunInstallParams<'a> {
    pub tenant_id: Uuid,
    pub tenant_name: &'a str,
    pub site_id: Uuid,
    pub domain: &'a str,
    pub preset: &'a str,
    pub overwrite: bool,
    pub auto_create_db: bool,
    pub run_post_install: bool,
    pub actor_user_id: Uuid,
}

pub async fn run_install(st: &AppState, p: RunInstallParams<'_>) -> Result<Value, ApiError> {
    let preset = p.preset.trim().to_lowercase();
    if !matches!(
        preset.as_str(),
        "wordpress"
            | "wordpress_update"
            | "nodejs"
            | "rust"
            | "python"
            | "php"
            | "static"
            | "proxy"
    ) {
        return Err(ApiError::BadRequest("invalid_installer_preset"));
    }

    let mut db_name = String::new();
    let mut db_user = String::new();
    let mut db_password = String::new();
    let mut db_created = false;

    if preset == "wordpress" && p.auto_create_db {
        let existing =
            db::hosting::list_databases(&st.pool, Some(p.tenant_id), Some(p.site_id)).await?;
        if let Some(first) = existing.first() {
            db_name = first.db_name.clone();
            db_user = first.db_user.clone();
            let (ct, nonce) =
                db::hosting::get_database_secret(&st.pool, first.id, Some(p.tenant_id))
                    .await?
                    .ok_or(ApiError::Internal("db_secret_missing".into()))?;
            let nonce: [u8; 12] = nonce
                .try_into()
                .map_err(|_| ApiError::Internal("db_secret_nonce".into()))?;
            let aad = p.tenant_id.to_string();
            let plain = db::crypto::open(
                &st.key,
                &db::crypto::Sealed {
                    ciphertext: ct,
                    nonce,
                },
                "db_pass",
                Some(&aad),
            )
            .map_err(|e| ApiError::Internal(e.to_string()))?;
            db_password = String::from_utf8(plain)
                .map_err(|_| ApiError::Internal("db_secret_utf8".into()))?;
            let engine = first.engine.clone();
            agent_client::provision_database(
                st.cfg.agent_socket_path.clone(),
                engine,
                db_name.clone(),
                db_user.clone(),
                db_password.clone(),
            )
            .await
            .map_err(ApiError::Internal)?;
        } else {
            let suffix = &Uuid::new_v4().simple().to_string()[..6];
            let base = slug_for_db(p.domain);
            let candidate_db = format!("wp_{base}_{suffix}");
            let candidate_user = format!("u_{base}_{suffix}");
            let plain_pass = generate_db_password(24);
            let aad = p.tenant_id.to_string();
            let sealed = db::crypto::seal(&st.key, plain_pass.as_bytes(), "db_pass", Some(&aad))
                .map_err(|e| ApiError::Internal(e.to_string()))?;

            let new_id = db::hosting::create_database(
                &st.pool,
                db::hosting::NewDbResource {
                    tenant_id: p.tenant_id,
                    site_id: Some(p.site_id),
                    engine: "mariadb",
                    db_name: &candidate_db,
                    db_user: &candidate_user,
                    ciphertext: &sealed.ciphertext,
                    nonce: &sealed.nonce,
                },
            )
            .await?;

            if let Err(err) = agent_client::provision_database(
                st.cfg.agent_socket_path.clone(),
                "mariadb".into(),
                candidate_db.clone(),
                candidate_user.clone(),
                plain_pass.clone(),
            )
            .await
            {
                let _ = db::hosting::delete_database(&st.pool, new_id, Some(p.tenant_id)).await;
                return Err(ApiError::Internal(err));
            }

            db_name = candidate_db;
            db_user = candidate_user;
            db_password = plain_pass;
            db_created = true;
        }
    }

    let resp = agent_client::install_site_app(
        st.cfg.agent_socket_path.clone(),
        InstallSiteAppRequest {
            envelope: None,
            tenant_name: p.tenant_name.to_string(),
            domain: p.domain.to_string(),
            preset: preset.clone(),
            overwrite: p.overwrite,
            run_post_install: p.run_post_install,
            db_name: db_name.clone(),
            db_user: db_user.clone(),
            db_password,
            db_host: "127.0.0.1".into(),
        },
    )
    .await
    .map_err(ApiError::Internal)?;

    db::repo::audit(
        &st.pool,
        Some(p.actor_user_id),
        Some(p.tenant_id),
        "site.install_app",
        Some(("site", p.domain)),
        "success",
        json!({
            "preset": resp.preset,
            "overwrite": p.overwrite,
            "db_created": db_created,
            "files_count": resp.files_created.len()
        }),
    )
    .await?;

    Ok(json!({
        "ok": true,
        "preset": resp.preset,
        "files_created": resp.files_created,
        "message": resp.message,
        "db_created": db_created,
        "db_name": if db_name.is_empty() { Value::Null } else { json!(db_name) },
        "db_user": if db_user.is_empty() { Value::Null } else { json!(db_user) },
    }))
}

pub async fn install_site_app(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<InstallAppReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;

    let preset = req
        .preset
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(&site.runtime_type);

    let out = run_install(
        &st,
        RunInstallParams {
            tenant_id: site.tenant_id,
            tenant_name: &site.tenant_name,
            site_id: site.id,
            domain: &site.domain,
            preset,
            overwrite: req.overwrite.unwrap_or(false),
            auto_create_db: req.auto_create_db.unwrap_or(true),
            run_post_install: req.run_post_install.unwrap_or(false),
            actor_user_id: s.user_id,
        },
    )
    .await?;
    Ok(Json(out))
}

/// Dipanggil setelah `create_site`. Kegagalan installer dikembalikan sebagai JSON warning
/// tanpa membatalkan provisioning site.
pub async fn after_create(
    st: &AppState,
    s: &AuthSession,
    enabled: bool,
    site_id: Uuid,
) -> Option<Value> {
    if !enabled {
        return None;
    }
    let site = db::sites::get_site(&st.pool, site_id, None).await.ok()??;
    let wp = site.runtime_type == "wordpress";
    match run_install(
        st,
        RunInstallParams {
            tenant_id: site.tenant_id,
            tenant_name: &site.tenant_name,
            site_id,
            domain: &site.domain,
            preset: &site.runtime_type,
            overwrite: true,
            auto_create_db: wp,
            run_post_install: false,
            actor_user_id: s.user_id,
        },
    )
    .await
    {
        Ok(v) => Some(v),
        Err(e) => Some(json!({ "ok": false, "error": format!("{e:?}") })),
    }
}

fn parse_wp_version_php(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("$wp_version") {
            if let Some(q1) = rest.find('\'') {
                let tail = &rest[q1 + 1..];
                if let Some(q2) = tail.find('\'') {
                    return Some(tail[..q2].to_string());
                }
            }
        }
    }
    None
}

async fn fetch_latest_wp_version() -> Option<String> {
    static CACHE: OnceLock<Mutex<Option<(Instant, String)>>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((ts, ver)) = guard.as_ref() {
            if ts.elapsed() < Duration::from_secs(3600) {
                return Some(ver.clone());
            }
        }
    }
    let fetched = tokio::task::spawn_blocking(|| -> Option<String> {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--max-time",
                "8",
                "https://api.wordpress.org/core/version-check/1.7/",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let v: Value = serde_json::from_slice(&out.stdout).ok()?;
        v.get("offers")?
            .as_array()?
            .first()?
            .get("current")?
            .as_str()
            .map(String::from)
    })
    .await
    .ok()
    .flatten();
    if let Some(ref ver) = fetched {
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((Instant::now(), ver.clone()));
        }
    }
    fetched
}

pub async fn wp_status(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let installed = agent_client::file_read(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name.clone(),
        site.domain.clone(),
        "wp-includes/version.php".into(),
    )
    .await
    .ok()
    .and_then(|raw| parse_wp_version_php(&raw));
    let latest = fetch_latest_wp_version().await;
    let update_available = match (&installed, &latest) {
        (Some(cur), Some(lat)) => cur != lat,
        _ => false,
    };
    Ok(Json(json!({
        "installed_version": installed,
        "latest_version": latest,
        "update_available": update_available,
    })))
}
