//! File Manager Routes (`panel-api`) dengan dukungan Base64url agar lolos Cloudflare Managed WAF.
use crate::{
    agent_client, error::ApiError, session::AuthSession, sites::load_authorized_site,
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue},
    response::IntoResponse,
    Json,
};
use base64::{
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
    Engine as _,
};
use domain::host_sec::validate_rel_path;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

fn decode_b64_utf8(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let bytes = URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| URL_SAFE.decode(trimmed))
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| STANDARD.decode(trimmed))
        .map_err(|_| ApiError::BadRequest("invalid_base64"))?;
    String::from_utf8(bytes).map_err(|_| ApiError::BadRequest("invalid_utf8"))
}

fn resolve_path(
    plain: Option<String>,
    b64: Option<String>,
    allow_empty: bool,
) -> Result<String, ApiError> {
    let resolved = match (b64, plain) {
        (Some(b), _) if !b.trim().is_empty() => decode_b64_utf8(&b)?,
        (Some(_), None) => String::new(),
        (_, Some(p)) => p,
        (None, None) => String::new(),
    };
    if resolved.is_empty() && allow_empty {
        return Ok(resolved);
    }
    validate_rel_path(&resolved).map_err(|_| ApiError::BadRequest("invalid_path"))?;
    Ok(resolved)
}

#[derive(Deserialize)]
pub struct PathQuery {
    path: Option<String>,
    path_b64: Option<String>,
}

pub async fn file_list(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let rel = resolve_path(q.path, q.path_b64, true)?;
    let entries = agent_client::file_list(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel,
    )
    .await
    .map_err(ApiError::Internal)?;
    let items: Vec<Value> = entries
        .into_iter()
        .map(|e| {
            json!({
                "name": e.name,
                "is_dir": e.is_dir,
                "size": e.size,
                "owner": e.owner,
                "permissions": e.permissions,
                "modified_at": e.modified_at,
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn file_read(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let rel = resolve_path(q.path, q.path_b64, false)?;
    let content = agent_client::file_read(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel,
    )
    .await
    .map_err(ApiError::Internal)?;
    Ok(Json(json!({ "content": content })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileWriteReq {
    path: Option<String>,
    path_b64: Option<String>,
    content: Option<String>,
    content_b64: Option<String>,
}

pub async fn file_write(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileWriteReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let rel = resolve_path(req.path, req.path_b64, false)?;
    let content = match (req.content_b64, req.content) {
        (Some(b), _) => decode_b64_utf8(&b)?,
        (None, Some(c)) => c,
        (None, None) => return Err(ApiError::BadRequest("content_required")),
    };
    agent_client::file_write(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel.clone(),
        content,
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.write",
        Some(("site", &rel)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileMkdirReq {
    path: Option<String>,
    path_b64: Option<String>,
}

pub async fn file_mkdir(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileMkdirReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let rel = resolve_path(req.path, req.path_b64, false)?;
    agent_client::file_mkdir(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.mkdir",
        Some(("site", &rel)),
        "success",
        json!({}),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTransferReq {
    from_path: Option<String>,
    from_path_b64: Option<String>,
    to_path: Option<String>,
    to_path_b64: Option<String>,
}

pub async fn file_rename(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileTransferReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let from = resolve_path(req.from_path, req.from_path_b64, false)?;
    let to = resolve_path(req.to_path, req.to_path_b64, false)?;
    agent_client::file_rename(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        from.clone(),
        to.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.rename",
        Some(("site", &to)),
        "success",
        json!({ "from": from }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn file_copy(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileTransferReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let from = resolve_path(req.from_path, req.from_path_b64, false)?;
    let to = resolve_path(req.to_path, req.to_path_b64, false)?;
    agent_client::file_copy(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        from.clone(),
        to.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.copy",
        Some(("site", &to)),
        "success",
        json!({ "from": from }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChmodReq {
    path: Option<String>,
    path_b64: Option<String>,
    mode: String,
}

pub async fn file_chmod(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileChmodReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let rel = resolve_path(req.path, req.path_b64, false)?;
    let trimmed = req.mode.trim();
    if !(3..=4).contains(&trimmed.len()) || !trimmed.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        return Err(ApiError::BadRequest("invalid_mode"));
    }
    let parsed =
        u32::from_str_radix(trimmed, 8).map_err(|_| ApiError::BadRequest("invalid_mode"))?;
    if parsed > 0o777 {
        return Err(ApiError::BadRequest("invalid_mode"));
    }
    agent_client::file_chmod(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel.clone(),
        parsed,
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.chmod",
        Some(("site", &rel)),
        "success",
        json!({ "mode": format!("{parsed:04o}") }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileCompressReq {
    source_path: Option<String>,
    source_path_b64: Option<String>,
    archive_path: Option<String>,
    archive_path_b64: Option<String>,
}

pub async fn file_compress(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileCompressReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let source = resolve_path(req.source_path, req.source_path_b64, false)?;
    let archive = resolve_path(req.archive_path, req.archive_path_b64, false)?;
    agent_client::file_compress(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        source.clone(),
        archive.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.compress",
        Some(("site", &archive)),
        "success",
        json!({ "source": source }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileExtractReq {
    archive_path: Option<String>,
    archive_path_b64: Option<String>,
    dest_path: Option<String>,
    dest_path_b64: Option<String>,
}

pub async fn file_extract(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Json(req): Json<FileExtractReq>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let archive = resolve_path(req.archive_path, req.archive_path_b64, false)?;
    let dest = resolve_path(req.dest_path, req.dest_path_b64, true)?;
    agent_client::file_extract(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        archive.clone(),
        dest.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.extract",
        Some(("site", &archive)),
        "success",
        json!({ "dest": dest }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn file_download(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, false).await?;
    let rel = resolve_path(q.path, q.path_b64, false)?;
    let content = agent_client::file_read(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    let raw_name = rel.rsplit('/').next().unwrap_or("download.txt");
    let safe_name: String = raw_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    let final_name = if safe_name.is_empty() {
        "download.txt".to_string()
    } else {
        safe_name
    };
    let disp = HeaderValue::from_str(&format!("attachment; filename=\"{final_name}\""))
        .map_err(|_| ApiError::BadRequest("invalid_path"))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (header::CONTENT_DISPOSITION, disp),
        ],
        content,
    ))
}

pub async fn file_delete(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<PathQuery>,
) -> Result<Json<Value>, ApiError> {
    let site = load_authorized_site(&st.pool, &s, id, true).await?;
    let rel = resolve_path(q.path, q.path_b64, false)?;
    agent_client::file_delete(
        st.cfg.agent_socket_path.clone(),
        site.tenant_name,
        site.domain,
        rel.clone(),
    )
    .await
    .map_err(ApiError::Internal)?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(site.tenant_id),
        "file.delete",
        Some(("site", &rel)),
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
    fn decodes_url_safe_base64_and_rejects_traversal() {
        assert_eq!(
            resolve_path(None, Some("d3AtY29uZmlnLnBocA".into()), false).unwrap(),
            "wp-config.php"
        );
        let php = "<?php define('DB_NAME', 'wp_x');";
        let php_b64 = URL_SAFE_NO_PAD.encode(php.as_bytes());
        assert_eq!(decode_b64_utf8(&php_b64).unwrap(), php);
        let evil = URL_SAFE_NO_PAD.encode(b"../etc/passwd");
        assert!(resolve_path(None, Some(evil), false).is_err());
    }
}
