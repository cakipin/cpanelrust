//! Streaming SQL Dump Importer (`POST /api/v1/databases/{id}/import-dump`).
//! Men-stream file `.sql` / `.sql.gz` (<= 50 MB) langsung ke disk staging
//! tanpa menahan puluhan MB di RAM, lalu mendelegasikan eksekusi least-privilege ke `agentd`.

use crate::{agent_client, error::ApiError, hosting, session::AuthSession, state::AppState};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use http_body_util::BodyExt;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::Instant,
};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

pub const MAX_DUMP_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;
const STAGE_DIR: &str = "/var/lib/cpanelrust/tmp-imports";

static ACTIVE_IMPORTS: OnceLock<Mutex<HashSet<Uuid>>> = OnceLock::new();

struct DbImportLockGuard(Uuid);

impl DbImportLockGuard {
    fn acquire(db_id: Uuid) -> Result<Self, ApiError> {
        let lock = ACTIVE_IMPORTS.get_or_init(|| Mutex::new(HashSet::new()));
        let mut guard = lock
            .lock()
            .map_err(|_| ApiError::Internal("import_lock_poisoned".into()))?;
        if !guard.insert(db_id) {
            return Err(ApiError::Conflict("import_already_running"));
        }
        Ok(Self(db_id))
    }
}

impl Drop for DbImportLockGuard {
    fn drop(&mut self) {
        if let Some(lock) = ACTIVE_IMPORTS.get() {
            if let Ok(mut guard) = lock.lock() {
                guard.remove(&self.0);
            }
        }
    }
}

struct TempFileCleanup(PathBuf);

impl Drop for TempFileCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportDumpQuery {
    #[serde(default)]
    pub clean: bool,
}

fn sanitize_filename(raw: Option<&str>) -> String {
    let s = raw.unwrap_or("dump.sql").trim();
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(120)
        .collect();
    if cleaned.is_empty() {
        "dump.sql".into()
    } else {
        cleaned
    }
}

pub async fn import_database_dump(
    State(st): State<AppState>,
    s: AuthSession,
    Path(id): Path<Uuid>,
    Query(q): Query<ImportDumpQuery>,
    headers: HeaderMap,
    mut body: Body,
) -> Result<Response, ApiError> {
    let target = hosting::load_authorized_database(&st.pool, &s, id, true).await?;
    let _import_lock = DbImportLockGuard::acquire(target.id)?;
    let started = Instant::now();
    let filename = sanitize_filename(headers.get("x-dump-filename").and_then(|v| v.to_str().ok()));

    let stage_dir = PathBuf::from(STAGE_DIR);
    tokio::fs::create_dir_all(&stage_dir)
        .await
        .map_err(|e| ApiError::Internal(format!("gagal membuat direktori staging: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&stage_dir, std::fs::Permissions::from_mode(0o750));
    }

    let staged_path = stage_dir.join(format!("imp-{}.bin", Uuid::new_v4()));
    let _cleanup = TempFileCleanup(staged_path.clone());

    let mut file = tokio::fs::File::create(&staged_path)
        .await
        .map_err(|e| ApiError::Internal(format!("gagal membuat file staging: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staged_path, std::fs::Permissions::from_mode(0o640));
    }

    let mut uploaded_bytes: u64 = 0;
    while let Some(frame_res) = body.frame().await {
        let frame = match frame_res {
            Ok(f) => f,
            Err(e) => {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": format!("gagal membaca stream upload: {e}") })),
                )
                    .into_response());
            }
        };
        if let Some(chunk) = frame.data_ref() {
            uploaded_bytes = uploaded_bytes.saturating_add(chunk.len() as u64);
            if uploaded_bytes > MAX_DUMP_UPLOAD_BYTES {
                return Ok((
                    StatusCode::PAYLOAD_TOO_LARGE,
                    Json(json!({ "error": "Ukuran file dump melebihi batas maksimal 50 MB." })),
                )
                    .into_response());
            }
            file.write_all(chunk)
                .await
                .map_err(|e| ApiError::Internal(format!("gagal menulis file staging: {e}")))?;
        }
    }
    file.flush()
        .await
        .map_err(|e| ApiError::Internal(format!("gagal flush file staging: {e}")))?;
    drop(file);

    if uploaded_bytes == 0 {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "File SQL dump kosong." })),
        )
            .into_response());
    }

    let db_password = hosting::load_database_password(&st, &target).await?;
    let staged_str = staged_path.to_string_lossy().into_owned();
    let rpc = agent_client::import_database_dump(
        st.cfg.agent_socket_path.clone(),
        target.engine.clone(),
        target.db_name.clone(),
        target.db_user.clone(),
        db_password,
        staged_str,
        q.clean,
    )
    .await;

    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match rpc {
        Ok((sql_bytes, compressed, message)) => {
            db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(target.tenant_id),
                "database.import_dump",
                Some(("db", &target.db_name)),
                "success",
                json!({
                    "filename": filename,
                    "uploaded_bytes": uploaded_bytes,
                    "sql_bytes": sql_bytes,
                    "compressed": compressed,
                    "clean_applied": q.clean,
                    "duration_ms": duration_ms,
                }),
            )
            .await?;
            Ok((
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "uploaded_bytes": uploaded_bytes,
                    "sql_bytes": sql_bytes,
                    "compressed": compressed,
                    "clean_applied": q.clean,
                    "duration_ms": duration_ms,
                    "message": message,
                })),
            )
                .into_response())
        }
        Err(err) => {
            let _ = db::repo::audit(
                &st.pool,
                Some(s.user_id),
                Some(target.tenant_id),
                "database.import_dump",
                Some(("db", &target.db_name)),
                "failure",
                json!({
                    "filename": filename,
                    "uploaded_bytes": uploaded_bytes,
                    "clean_applied": q.clean,
                    "duration_ms": duration_ms,
                }),
            )
            .await;
            Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": err }))).into_response())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_flight_db_import_lock_blocks_concurrent_same_db() {
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        let g1 = DbImportLockGuard::acquire(id1).expect("first lock must succeed");
        assert!(DbImportLockGuard::acquire(id1).is_err());
        let g2 = DbImportLockGuard::acquire(id2).expect("different db must succeed");
        drop(g1);
        drop(g2);
        let _g3 = DbImportLockGuard::acquire(id1).expect("lock must be released on drop");
    }
}
