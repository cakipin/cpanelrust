//! Mini-BaaS Control Plane (`/api/v1/baas/*`) & Auto-REST Gateway (`/baas/v1/{project_id}/{table}`).
//! Menggunakan koneksi least-privilege `agent_client::query_database` tanpa mengubah `agentd`.

use crate::{agent_client, error::ApiError, hosting, session::AuthSession, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use db::baas::{BaasApiKeyRow, BaasProjectRow, VerifiedBaasKey};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use uuid::Uuid;

// ---------- Helpers: Key Gen, Hashing & Strict SQL Sanitization ----------

fn sha256_hex(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

fn generate_baas_key(role: &str) -> (String, String, String) {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    let tag = if role == "service_role" {
        "cr_srv_"
    } else {
        "cr_anon_"
    };
    let plaintext = format!("{tag}{}", hex::encode(bytes));
    let prefix: String = plaintext.chars().take(14).collect();
    let hash = sha256_hex(&plaintext);
    (plaintext, prefix, hash)
}

pub(crate) fn is_valid_pg_ident(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn quote_pg_ident(s: &str) -> Result<String, ApiError> {
    if !is_valid_pg_ident(s) {
        return Err(ApiError::BadRequest("invalid_sql_identifier"));
    }
    Ok(format!("\"{s}\""))
}

fn quote_pg_str(s: &str) -> Result<String, ApiError> {
    if s.contains('\0') {
        return Err(ApiError::BadRequest("invalid_null_byte"));
    }
    Ok(format!("'{}'", s.replace('\'', "''")))
}

fn quote_pg_literal(v: &Value) -> Result<String, ApiError> {
    match v {
        Value::Null => Ok("NULL".into()),
        Value::Bool(b) => Ok(if *b { "TRUE".into() } else { "FALSE".into() }),
        Value::Number(n) => Ok(n.to_string()),
        Value::String(s) => quote_pg_str(s),
        Value::Array(_) | Value::Object(_) => {
            let s = serde_json::to_string(v).map_err(|_| ApiError::BadRequest("invalid_json"))?;
            Ok(format!("{}::jsonb", quote_pg_str(&s)?))
        }
    }
}

fn sanitize_origins(raw: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = raw
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 200
                && !s.contains('\n')
                && !s.contains('\r')
                && (s == "*" || s.starts_with("https://") || s.starts_with("http://"))
        })
        .take(20)
        .collect();
    if out.is_empty() {
        out.push("*".into());
    }
    out
}

fn project_json(p: &BaasProjectRow) -> Value {
    json!({
        "id": p.id,
        "tenant_id": p.tenant_id,
        "database_id": p.database_id,
        "db_name": p.db_name,
        "db_user": p.db_user,
        "engine": p.engine,
        "status": p.status,
        "allowed_origins": p.allowed_origins,
        "max_rows_per_request": p.max_rows_per_request,
        "rest_base_path": format!("/baas/v1/{}", p.id),
        "created_at": p.created_at,
        "updated_at": p.updated_at,
    })
}

fn key_json(k: &BaasApiKeyRow) -> Value {
    json!({
        "id": k.id,
        "project_id": k.project_id,
        "name": k.name,
        "role": k.role,
        "key_prefix": k.key_prefix,
        "revoked_at": k.revoked_at,
        "created_at": k.created_at,
    })
}

async fn load_authorized_project(
    st: &AppState,
    s: &AuthSession,
    project_id: Uuid,
    write: bool,
) -> Result<BaasProjectRow, ApiError> {
    let proj = db::baas::get_project_by_id(&st.pool, project_id, None)
        .await?
        .ok_or(ApiError::BadRequest("baas_project_not_found"))?;
    let _ = hosting::load_authorized_database(&st.pool, s, proj.database_id, write).await?;
    Ok(proj)
}

// ---------- Management Endpoints (/api/v1/baas/*) ----------

pub async fn get_by_database(
    State(st): State<AppState>,
    s: AuthSession,
    Path(db_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let target = hosting::load_authorized_database(&st.pool, &s, db_id, false).await?;
    let proj =
        db::baas::get_project_by_database(&st.pool, target.id, Some(target.tenant_id)).await?;
    let keys = match &proj {
        Some(p) => db::baas::list_api_keys(&st.pool, p.id)
            .await?
            .iter()
            .map(key_json)
            .collect(),
        None => Vec::new(),
    };
    Ok(Json(json!({
        "project": proj.as_ref().map(project_json),
        "keys": keys,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnableBaasReq {
    #[serde(default)]
    allowed_origins: Vec<String>,
    #[serde(default)]
    max_rows_per_request: Option<i32>,
}

pub async fn enable_baas(
    State(st): State<AppState>,
    s: AuthSession,
    Path(db_id): Path<Uuid>,
    Json(req): Json<EnableBaasReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let target = hosting::load_authorized_database(&st.pool, &s, db_id, true).await?;
    if target.engine != "postgresql" {
        return Err(ApiError::BadRequest("baas_requires_postgresql"));
    }
    if db::baas::get_project_by_database(&st.pool, target.id, Some(target.tenant_id))
        .await?
        .is_some()
    {
        return Err(ApiError::Conflict("baas_already_enabled"));
    }
    let max_rows = req.max_rows_per_request.unwrap_or(100);
    if !(1..=1000).contains(&max_rows) {
        return Err(ApiError::BadRequest("invalid_max_rows"));
    }
    let origins = sanitize_origins(req.allowed_origins);
    let proj =
        db::baas::create_project(&st.pool, target.tenant_id, target.id, &origins, max_rows).await?;

    let (anon_plain, anon_prefix, anon_hash) = generate_baas_key("anon");
    let (srv_plain, srv_prefix, srv_hash) = generate_baas_key("service_role");
    let anon_row = db::baas::create_api_key(
        &st.pool,
        proj.id,
        "Default Anon (Read-Only)",
        "anon",
        &anon_prefix,
        &anon_hash,
    )
    .await?;
    let srv_row = db::baas::create_api_key(
        &st.pool,
        proj.id,
        "Default Service Role (Full CRUD)",
        "service_role",
        &srv_prefix,
        &srv_hash,
    )
    .await?;

    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(target.tenant_id),
        "baas.enable",
        Some(("db", &target.db_name)),
        "success",
        json!({ "project_id": proj.id, "max_rows": max_rows }),
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "project": project_json(&proj),
            "initial_keys": [
                { "id": anon_row.id, "name": anon_row.name, "role": anon_row.role, "key": anon_plain },
                { "id": srv_row.id, "name": srv_row.name, "role": srv_row.role, "key": srv_plain },
            ]
        })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateBaasReq {
    status: String,
    allowed_origins: Vec<String>,
    max_rows_per_request: i32,
}

pub async fn update_project(
    State(st): State<AppState>,
    s: AuthSession,
    Path(project_id): Path<Uuid>,
    Json(req): Json<UpdateBaasReq>,
) -> Result<Json<Value>, ApiError> {
    let proj = load_authorized_project(&st, &s, project_id, true).await?;
    if !matches!(req.status.as_str(), "active" | "suspended") {
        return Err(ApiError::BadRequest("invalid_baas_status"));
    }
    if !(1..=1000).contains(&req.max_rows_per_request) {
        return Err(ApiError::BadRequest("invalid_max_rows"));
    }
    let origins = sanitize_origins(req.allowed_origins);
    let updated = db::baas::update_project(
        &st.pool,
        proj.id,
        &req.status,
        &origins,
        req.max_rows_per_request,
    )
    .await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(proj.tenant_id),
        "baas.update",
        Some(("baas", &proj.id.to_string())),
        "success",
        json!({ "status": updated.status, "max_rows": updated.max_rows_per_request }),
    )
    .await?;
    Ok(Json(json!({ "project": project_json(&updated) })))
}

pub async fn delete_project(
    State(st): State<AppState>,
    s: AuthSession,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let proj = load_authorized_project(&st, &s, project_id, true).await?;
    let _ = db::baas::delete_project(&st.pool, proj.id).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(proj.tenant_id),
        "baas.disable",
        Some(("baas", &proj.id.to_string())),
        "success",
        json!({ "db_name": proj.db_name }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateBaasKeyReq {
    name: String,
    role: String,
}

pub async fn create_api_key(
    State(st): State<AppState>,
    s: AuthSession,
    Path(project_id): Path<Uuid>,
    Json(req): Json<CreateBaasKeyReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let proj = load_authorized_project(&st, &s, project_id, true).await?;
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiError::BadRequest("invalid_key_name"));
    }
    if !matches!(req.role.as_str(), "anon" | "service_role") {
        return Err(ApiError::BadRequest("invalid_key_role"));
    }
    let (plain, prefix, hash) = generate_baas_key(&req.role);
    let row = db::baas::create_api_key(&st.pool, proj.id, name, &req.role, &prefix, &hash).await?;
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(proj.tenant_id),
        "baas.key.create",
        Some(("baas", &proj.id.to_string())),
        "success",
        json!({ "key_id": row.id, "role": row.role }),
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "key_meta": key_json(&row), "key": plain })),
    ))
}

pub async fn revoke_api_key(
    State(st): State<AppState>,
    s: AuthSession,
    Path((project_id, key_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let proj = load_authorized_project(&st, &s, project_id, true).await?;
    let ok = db::baas::revoke_api_key(&st.pool, proj.id, key_id).await?;
    if !ok {
        return Err(ApiError::BadRequest("key_not_found"));
    }
    db::repo::audit(
        &st.pool,
        Some(s.user_id),
        Some(proj.tenant_id),
        "baas.key.revoke",
        Some(("baas", &proj.id.to_string())),
        "success",
        json!({ "key_id": key_id }),
    )
    .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Auto-REST Gateway (/baas/v1/{project_id}/{table}) ----------

fn extract_api_key(headers: &HeaderMap) -> Option<String> {
    if let Some(v) = headers.get("apikey").and_then(|v| v.to_str().ok()) {
        let t = v.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

fn cors_origin_header(allowed: &[String], req_origin: Option<&str>) -> Option<HeaderValue> {
    if allowed.iter().any(|o| o == "*") {
        return Some(HeaderValue::from_static("*"));
    }
    let origin = req_origin?;
    if allowed.iter().any(|o| o == origin) {
        return HeaderValue::from_str(origin).ok();
    }
    None
}

fn with_cors(mut resp: Response, allowed: &[String], req_headers: &HeaderMap) -> Response {
    let req_origin = req_headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    if let Some(val) = cors_origin_header(allowed, req_origin) {
        let h = resp.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST, PATCH, DELETE, OPTIONS"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("apikey, authorization, content-type"),
        );
    }
    resp
}

fn build_where_clauses(params: &HashMap<String, String>) -> Result<Vec<String>, ApiError> {
    let mut clauses = Vec::new();
    for (k, v) in params {
        if matches!(k.as_str(), "limit" | "offset" | "order" | "select") {
            continue;
        }
        let col = quote_pg_ident(k)?;
        let (op, raw_val) = if let Some(rest) = v.strip_prefix("eq.") {
            ("=", rest)
        } else if let Some(rest) = v.strip_prefix("neq.") {
            ("!=", rest)
        } else if let Some(rest) = v.strip_prefix("gt.") {
            (">", rest)
        } else if let Some(rest) = v.strip_prefix("gte.") {
            (">=", rest)
        } else if let Some(rest) = v.strip_prefix("lt.") {
            ("<", rest)
        } else if let Some(rest) = v.strip_prefix("lte.") {
            ("<=", rest)
        } else if let Some(rest) = v.strip_prefix("ilike.") {
            ("ILIKE", rest)
        } else {
            return Err(ApiError::BadRequest("invalid_filter_operator"));
        };
        clauses.push(format!("{col} {op} {}", quote_pg_str(raw_val)?));
    }
    clauses.sort();
    Ok(clauses)
}

fn build_select_sql(
    table: &str,
    params: &HashMap<String, String>,
    max_rows: i32,
) -> Result<(String, u32, u32), ApiError> {
    let q_table = quote_pg_ident(table)?;
    let limit = params
        .get("limit")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(max_rows)
        .clamp(1, max_rows.clamp(1, 1000)) as u32;
    let offset = params
        .get("offset")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        .min(100_000);
    let clauses = build_where_clauses(params)?;
    let mut sql = format!("SELECT * FROM {q_table}");
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    if let Some(ord) = params.get("order") {
        let mut parts = ord.splitn(2, '.');
        let col = quote_pg_ident(parts.next().unwrap_or(""))?;
        let dir = match parts.next().unwrap_or("asc").to_ascii_lowercase().as_str() {
            "desc" => "DESC",
            "asc" => "ASC",
            _ => return Err(ApiError::BadRequest("invalid_order_direction")),
        };
        sql.push_str(&format!(" ORDER BY {col} {dir}"));
    }
    sql.push_str(&format!(" LIMIT {limit} OFFSET {offset};"));
    Ok((sql, limit, offset))
}

fn build_insert_sql(table: &str, body: &Map<String, Value>) -> Result<String, ApiError> {
    if body.is_empty() || body.len() > 64 {
        return Err(ApiError::BadRequest("invalid_insert_payload"));
    }
    let q_table = quote_pg_ident(table)?;
    let mut cols = Vec::with_capacity(body.len());
    let mut vals = Vec::with_capacity(body.len());
    for (k, v) in body {
        cols.push(quote_pg_ident(k)?);
        vals.push(quote_pg_literal(v)?);
    }
    Ok(format!(
        "INSERT INTO {q_table} ({}) VALUES ({}) RETURNING *;",
        cols.join(", "),
        vals.join(", ")
    ))
}

fn build_update_sql(
    table: &str,
    params: &HashMap<String, String>,
    body: &Map<String, Value>,
) -> Result<String, ApiError> {
    let clauses = build_where_clauses(params)?;
    if clauses.is_empty() {
        return Err(ApiError::BadRequest("filter_required_for_update"));
    }
    if body.is_empty() || body.len() > 64 {
        return Err(ApiError::BadRequest("invalid_update_payload"));
    }
    let q_table = quote_pg_ident(table)?;
    let mut sets = Vec::with_capacity(body.len());
    for (k, v) in body {
        sets.push(format!("{} = {}", quote_pg_ident(k)?, quote_pg_literal(v)?));
    }
    Ok(format!(
        "UPDATE {q_table} SET {} WHERE {} RETURNING *;",
        sets.join(", "),
        clauses.join(" AND ")
    ))
}

fn build_delete_sql(table: &str, params: &HashMap<String, String>) -> Result<String, ApiError> {
    let clauses = build_where_clauses(params)?;
    if clauses.is_empty() {
        return Err(ApiError::BadRequest("filter_required_for_delete"));
    }
    let q_table = quote_pg_ident(table)?;
    Ok(format!(
        "DELETE FROM {q_table} WHERE {} RETURNING *;",
        clauses.join(" AND ")
    ))
}

async fn authenticate_rest(
    st: &AppState,
    project_id: Uuid,
    headers: &HeaderMap,
    require_service_role: bool,
) -> Result<VerifiedBaasKey, ApiError> {
    let raw = extract_api_key(headers).ok_or(ApiError::Unauthorized)?;
    let verified = db::baas::verify_api_key(&st.pool, project_id, &sha256_hex(&raw))
        .await?
        .ok_or(ApiError::Unauthorized)?;
    if require_service_role && verified.role != "service_role" {
        return Err(ApiError::Forbidden);
    }
    Ok(verified)
}

async fn exec_rest_sql(
    st: &AppState,
    proj: &BaasProjectRow,
    sql: String,
    max_rows: u32,
) -> Result<Vec<Value>, ApiError> {
    let db_row = db::hosting::list_databases(&st.pool, Some(proj.tenant_id), None)
        .await?
        .into_iter()
        .find(|d| d.id == proj.database_id)
        .ok_or(ApiError::BadRequest("db_not_found"))?;
    let db_pass = hosting::load_database_password(st, &db_row).await?;
    let resp = agent_client::query_database(
        st.cfg.agent_socket_path.clone(),
        proj.engine.clone(),
        proj.db_name.clone(),
        proj.db_user.clone(),
        db_pass,
        sql,
        max_rows,
    )
    .await
    .map_err(|e| ApiError::Internal(format!("baas_query_error: {e}")))?;

    let mut out = Vec::with_capacity(resp.rows.len());
    for row in resp.rows {
        let mut obj = Map::new();
        for (i, col) in resp.columns.iter().enumerate() {
            let val = row.values.get(i).cloned().unwrap_or_default();
            obj.insert(col.clone(), Value::String(val));
        }
        out.push(Value::Object(obj));
    }
    Ok(out)
}

pub async fn rest_options(
    State(st): State<AppState>,
    Path((project_id, _table)): Path<(Uuid, String)>,
    headers: HeaderMap,
) -> Response {
    let origins = db::baas::get_project_by_id(&st.pool, project_id, None)
        .await
        .ok()
        .flatten()
        .map(|p| p.allowed_origins)
        .unwrap_or_else(|| vec!["*".into()]);
    with_cors(StatusCode::NO_CONTENT.into_response(), &origins, &headers)
}

pub async fn rest_select(
    State(st): State<AppState>,
    Path((project_id, table)): Path<(Uuid, String)>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let v = authenticate_rest(&st, project_id, &headers, false).await?;
    let (sql, limit, offset) = build_select_sql(&table, &params, v.project.max_rows_per_request)?;
    let data = exec_rest_sql(&st, &v.project, sql, limit).await?;
    let body = json!({ "data": data, "count": data.len(), "limit": limit, "offset": offset });
    Ok(with_cors(
        Json(body).into_response(),
        &v.project.allowed_origins,
        &headers,
    ))
}

pub async fn rest_insert(
    State(st): State<AppState>,
    Path((project_id, table)): Path<(Uuid, String)>,
    headers: HeaderMap,
    Json(payload): Json<Map<String, Value>>,
) -> Result<Response, ApiError> {
    let v = authenticate_rest(&st, project_id, &headers, true).await?;
    let sql = build_insert_sql(&table, &payload)?;
    let data = exec_rest_sql(&st, &v.project, sql, 10).await?;
    let resp = (StatusCode::CREATED, Json(json!({ "data": data }))).into_response();
    Ok(with_cors(resp, &v.project.allowed_origins, &headers))
}

pub async fn rest_update(
    State(st): State<AppState>,
    Path((project_id, table)): Path<(Uuid, String)>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    Json(payload): Json<Map<String, Value>>,
) -> Result<Response, ApiError> {
    let v = authenticate_rest(&st, project_id, &headers, true).await?;
    let sql = build_update_sql(&table, &params, &payload)?;
    let data = exec_rest_sql(&st, &v.project, sql, 100).await?;
    Ok(with_cors(
        Json(json!({ "data": data })).into_response(),
        &v.project.allowed_origins,
        &headers,
    ))
}

pub async fn rest_delete(
    State(st): State<AppState>,
    Path((project_id, table)): Path<(Uuid, String)>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let v = authenticate_rest(&st, project_id, &headers, true).await?;
    let sql = build_delete_sql(&table, &params)?;
    let data = exec_rest_sql(&st, &v.project, sql, 100).await?;
    Ok(with_cors(
        Json(json!({ "data": data })).into_response(),
        &v.project.allowed_origins,
        &headers,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_pg_identifiers_and_blocks_sql_injection() {
        assert!(is_valid_pg_ident("users"));
        assert!(is_valid_pg_ident("wp_posts_2"));
        assert!(!is_valid_pg_ident(""));
        assert!(!is_valid_pg_ident("1invalid"));
        assert!(!is_valid_pg_ident("users; DROP TABLE users;"));
        assert!(!is_valid_pg_ident("users\" --"));
    }

    #[test]
    fn builds_safe_select_and_blocks_unfiltered_delete_or_patch() {
        let mut q = HashMap::new();
        q.insert("limit".into(), "9999".into());
        q.insert("status".into(), "eq.active' OR '1'='1".into());
        q.insert("order".into(), "id.desc".into());
        let (sql, lim, off) = build_select_sql("users", &q, 100).unwrap();
        assert_eq!(lim, 100);
        assert_eq!(off, 0);
        assert!(sql.contains("SELECT * FROM \"users\""));
        assert!(sql.contains("\"status\" = 'active'' OR ''1''=''1'"));
        assert!(sql.contains("ORDER BY \"id\" DESC LIMIT 100 OFFSET 0;"));

        let empty = HashMap::new();
        assert!(build_delete_sql("users", &empty).is_err());
        let mut body = Map::new();
        body.insert("name".into(), Value::String("x".into()));
        assert!(build_update_sql("users", &empty, &body).is_err());
    }

    #[test]
    fn generates_prefixed_hashed_baas_keys() {
        let (anon, p1, h1) = generate_baas_key("anon");
        assert!(anon.starts_with("cr_anon_"));
        assert_eq!(p1.len(), 14);
        assert_eq!(h1.len(), 64);

        let (srv, p2, h2) = generate_baas_key("service_role");
        assert!(srv.starts_with("cr_srv_"));
        assert_eq!(p2.len(), 14);
        assert_eq!(h2.len(), 64);
        assert_ne!(h1, h2);
    }
}
