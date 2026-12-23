//! Sinkronisasi metadata `database_resources`, `secrets`, dan user/role DB saat backup & restore.
use crate::{agent_client, error::ApiError, state::AppState};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DbBackupManifestItem {
    pub tenant_id: Uuid,
    pub site_id: Option<Uuid>,
    pub domain: Option<String>,
    pub engine: String,
    pub db_name: String,
    pub db_user: String,
    pub ciphertext_b64: String,
    pub nonce_b64: String,
}

pub fn extract_archive_name(notes: &str) -> Option<String> {
    let start = notes.find("cpanelrust-backup-")?;
    let rest = &notes[start..];
    let end = rest.find(".tar.gz")?;
    let candidate = &rest[..end + ".tar.gz".len()];
    if candidate.len() <= 96
        && !candidate.contains("..")
        && !candidate.contains('/')
        && candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
    {
        Some(candidate.to_string())
    } else {
        None
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TenantBackupManifestItem {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SiteBackupManifestItem {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub domain: String,
    pub doc_root: String,
    pub runtime_type: String,
    pub php_version: Option<String>,
    pub proxy_port: Option<i32>,
    pub ssl_mode: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BackupManifestBundle {
    #[serde(default)]
    pub databases: Vec<DbBackupManifestItem>,
    #[serde(default)]
    pub tenants: Vec<TenantBackupManifestItem>,
    #[serde(default)]
    pub sites: Vec<SiteBackupManifestItem>,
}

pub fn parse_manifest_bundle(raw: &str) -> BackupManifestBundle {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return BackupManifestBundle::default();
    }
    if let Ok(bundle) = serde_json::from_str::<BackupManifestBundle>(trimmed) {
        return bundle;
    }
    if let Ok(databases) = serde_json::from_str::<Vec<DbBackupManifestItem>>(trimmed) {
        return BackupManifestBundle {
            databases,
            tenants: Vec::new(),
            sites: Vec::new(),
        };
    }
    BackupManifestBundle::default()
}

pub async fn build_manifest_json(pool: &db::PgPool) -> Result<String, ApiError> {
    let rows = db::hosting::list_database_manifests(pool).await?;
    let databases: Vec<DbBackupManifestItem> = rows
        .into_iter()
        .map(|r| DbBackupManifestItem {
            tenant_id: r.tenant_id,
            site_id: r.site_id,
            domain: r.domain,
            engine: r.engine,
            db_name: r.db_name,
            db_user: r.db_user,
            ciphertext_b64: STANDARD.encode(&r.ciphertext),
            nonce_b64: STANDARD.encode(&r.nonce),
        })
        .collect();
    let tenants: Vec<TenantBackupManifestItem> = db::sites::list_tenants(pool, None)
        .await?
        .into_iter()
        .map(|t| TenantBackupManifestItem {
            id: t.id,
            name: t.name,
        })
        .collect();
    let sites: Vec<SiteBackupManifestItem> = db::sites::list_sites(pool, None)
        .await?
        .into_iter()
        .map(|s| SiteBackupManifestItem {
            id: s.id,
            tenant_id: s.tenant_id,
            tenant_name: s.tenant_name,
            domain: s.domain,
            doc_root: s.doc_root,
            runtime_type: s.runtime_type,
            php_version: s.php_version,
            proxy_port: s.proxy_port,
            ssl_mode: s.ssl_mode,
        })
        .collect();
    let bundle = BackupManifestBundle {
        databases,
        tenants,
        sites,
    };
    serde_json::to_string(&bundle).map_err(|e| ApiError::Internal(e.to_string()))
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

fn derive_db_user(db_name: &str) -> String {
    let suffix = db_name.strip_prefix("wp_").unwrap_or(db_name);
    let mut u = format!("u_{suffix}");
    if u.len() > 32 {
        u.truncate(32);
    }
    u = u.trim_end_matches('_').to_string();
    if u.len() < 3 {
        format!("u_{db_name}_usr")
    } else {
        u
    }
}

fn match_site_and_tenant(
    db_name: &str,
    hint_domain: Option<&str>,
    sites: &[db::sites::SiteRow],
    default_tenant: Uuid,
) -> (Uuid, Option<Uuid>) {
    if let Some(d) = hint_domain {
        if let Some(s) = sites.iter().find(|s| s.domain.eq_ignore_ascii_case(d)) {
            return (s.tenant_id, Some(s.id));
        }
    }
    for s in sites {
        let slug = s.domain.replace('.', "_").to_ascii_lowercase();
        let label = s
            .domain
            .split('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if db_name.contains(&slug)
            || (!label.is_empty() && (db_name == label || db_name.contains(&format!("_{label}_"))))
        {
            return (s.tenant_id, Some(s.id));
        }
    }
    (default_tenant, None)
}

fn open_db_secret(
    key: &db::crypto::MasterKey,
    ct: Vec<u8>,
    nonce: Vec<u8>,
    tenant_id: Uuid,
) -> Option<String> {
    let nonce_arr: [u8; 12] = nonce.try_into().ok()?;
    let aad = tenant_id.to_string();
    let pt = db::crypto::open(
        key,
        &db::crypto::Sealed {
            ciphertext: ct,
            nonce: nonce_arr,
        },
        "db_pass",
        Some(&aad),
    )
    .ok()?;
    String::from_utf8(pt).ok()
}

pub async fn reconcile_restored_sites(
    st: &AppState,
    resp: &proto::v1::RestoreBackupResponse,
) -> Result<usize, ApiError> {
    let bundle = parse_manifest_bundle(&resp.db_manifest_json);
    if bundle.sites.is_empty() {
        return Ok(0);
    }

    let mut tenants = db::sites::list_tenants(&st.pool, None).await?;
    let mut tenant_by_name: HashMap<String, Uuid> = tenants
        .iter()
        .map(|t| (t.name.to_ascii_lowercase(), t.id))
        .collect();
    let mut tenant_by_id: HashMap<Uuid, String> =
        tenants.iter().map(|t| (t.id, t.name.clone())).collect();

    for t in &bundle.tenants {
        if !tenant_by_id.contains_key(&t.id)
            && !tenant_by_name.contains_key(&t.name.to_ascii_lowercase())
        {
            if let Ok(created) = db::sites::create_tenant(&st.pool, &t.name).await {
                tenant_by_id.insert(created.id, created.name.clone());
                tenant_by_name.insert(created.name.to_ascii_lowercase(), created.id);
                tenants.push(created);
            }
        }
    }

    let existing_sites = db::sites::list_sites(&st.pool, None).await?;
    let existing_domains: HashSet<String> = existing_sites
        .into_iter()
        .map(|s| s.domain.to_ascii_lowercase())
        .collect();

    let mut restored = 0usize;
    for s in bundle.sites {
        let dom_lc = s.domain.to_ascii_lowercase();
        if existing_domains.contains(&dom_lc) {
            continue;
        }
        let tenant_id = if tenant_by_id.contains_key(&s.tenant_id) {
            s.tenant_id
        } else if let Some(id) = tenant_by_name.get(&s.tenant_name.to_ascii_lowercase()) {
            *id
        } else if let Ok(created) = db::sites::create_tenant(&st.pool, &s.tenant_name).await {
            tenant_by_id.insert(created.id, created.name.clone());
            tenant_by_name.insert(created.name.to_ascii_lowercase(), created.id);
            created.id
        } else if let Some(first) = tenants.first() {
            first.id
        } else {
            continue;
        };
        let tenant_name = tenant_by_id
            .get(&tenant_id)
            .cloned()
            .unwrap_or_else(|| s.tenant_name.clone());

        if db::sites::create_site(
            &st.pool,
            tenant_id,
            &s.domain,
            &s.doc_root,
            &s.runtime_type,
            s.php_version.as_deref(),
            s.proxy_port,
        )
        .await
        .is_err()
        {
            continue;
        }

        let _ = agent_client::provision_site(
            st.cfg.agent_socket_path.clone(),
            proto::v1::ProvisionSiteRequest {
                envelope: None,
                tenant_name,
                domain: s.domain.clone(),
                doc_root: s.doc_root.clone(),
                runtime_type: s.runtime_type.clone(),
                php_version: s.php_version.unwrap_or_default(),
                proxy_port: s.proxy_port.unwrap_or(0),
                ssl_enabled: false,
                php_ini_values: Default::default(),
            },
        )
        .await;
        restored += 1;
    }

    Ok(restored)
}

pub async fn reconcile_restored_databases(
    st: &AppState,
    resp: &proto::v1::RestoreBackupResponse,
) -> Result<usize, ApiError> {
    let tenants = db::sites::list_tenants(&st.pool, None).await?;
    let Some(default_tenant) = tenants.first().map(|t| t.id) else {
        return Ok(0);
    };
    let valid_tenants: HashSet<Uuid> = tenants.iter().map(|t| t.id).collect();
    let sites = db::sites::list_sites(&st.pool, None).await?;
    let valid_sites: HashSet<Uuid> = sites.iter().map(|s| s.id).collect();
    let existing = db::hosting::list_databases(&st.pool, None, None).await?;
    let existing_by_name: HashMap<String, db::hosting::DbResourceRow> = existing
        .into_iter()
        .map(|d| (d.db_name.clone(), d))
        .collect();

    let manifest_items = parse_manifest_bundle(&resp.db_manifest_json).databases;
    let manifest_map: HashMap<(String, String), DbBackupManifestItem> = manifest_items
        .into_iter()
        .map(|m| ((m.engine.clone(), m.db_name.clone()), m))
        .collect();

    let discovered_map: HashMap<(String, String), proto::v1::RestoredDbConfig> = resp
        .discovered_configs
        .iter()
        .cloned()
        .map(|c| ((c.engine.clone(), c.db_name.clone()), c))
        .collect();

    let mut targets: Vec<(String, String)> = Vec::new();
    for db_name in &resp.restored_mariadb_dbs {
        targets.push(("mariadb".to_string(), db_name.clone()));
    }
    for db_name in &resp.restored_postgres_dbs {
        targets.push(("postgresql".to_string(), db_name.clone()));
    }

    let mut relinked = 0usize;
    for (engine, db_name) in targets {
        if let Some(ex) = existing_by_name.get(&db_name) {
            if let Ok(Some((ct, nonce))) =
                db::hosting::get_database_secret(&st.pool, ex.id, Some(ex.tenant_id)).await
            {
                if let Some(pw) = open_db_secret(&st.key, ct, nonce, ex.tenant_id) {
                    let _ = agent_client::provision_database(
                        st.cfg.agent_socket_path.clone(),
                        engine,
                        db_name,
                        ex.db_user.clone(),
                        pw,
                    )
                    .await;
                }
            }
            continue;
        }

        let (tenant_id, site_id, db_user, password) =
            if let Some(m) = manifest_map.get(&(engine.clone(), db_name.clone())) {
                let tid = if valid_tenants.contains(&m.tenant_id) {
                    m.tenant_id
                } else {
                    match_site_and_tenant(&db_name, m.domain.as_deref(), &sites, default_tenant).0
                };
                let sid = m.site_id.filter(|id| valid_sites.contains(id)).or_else(|| {
                    match_site_and_tenant(&db_name, m.domain.as_deref(), &sites, default_tenant).1
                });
                let pw = STANDARD
                    .decode(&m.ciphertext_b64)
                    .ok()
                    .zip(STANDARD.decode(&m.nonce_b64).ok())
                    .and_then(|(ct, nc)| open_db_secret(&st.key, ct, nc, m.tenant_id))
                    .filter(|p| p.len() >= 12)
                    .unwrap_or_else(|| generate_db_password(24));
                (tid, sid, m.db_user.clone(), pw)
            } else if let Some(disc) = discovered_map.get(&(engine.clone(), db_name.clone())) {
                let (tid, sid) =
                    match_site_and_tenant(&db_name, Some(&disc.domain), &sites, default_tenant);
                let pw = if disc.password.len() >= 12 && disc.password.len() <= 128 {
                    disc.password.clone()
                } else {
                    generate_db_password(24)
                };
                (tid, sid, disc.db_user.clone(), pw)
            } else {
                let (tid, sid) = match_site_and_tenant(&db_name, None, &sites, default_tenant);
                (tid, sid, derive_db_user(&db_name), generate_db_password(24))
            };

        agent_client::provision_database(
            st.cfg.agent_socket_path.clone(),
            engine.clone(),
            db_name.clone(),
            db_user.clone(),
            password.clone(),
        )
        .await
        .map_err(ApiError::Internal)?;

        let aad = tenant_id.to_string();
        let sealed = db::crypto::seal(&st.key, password.as_bytes(), "db_pass", Some(&aad))
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        db::hosting::create_database(
            &st.pool,
            db::hosting::NewDbResource {
                tenant_id,
                site_id,
                engine: &engine,
                db_name: &db_name,
                db_user: &db_user,
                ciphertext: &sealed.ciphertext,
                nonce: &sealed.nonce,
            },
        )
        .await?;
        relinked += 1;
    }

    Ok(relinked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn dummy_site(domain: &str, tenant_id: Uuid) -> db::sites::SiteRow {
        db::sites::SiteRow {
            id: Uuid::new_v4(),
            tenant_id,
            tenant_name: "tes".into(),
            domain: domain.into(),
            doc_root: format!("/var/www/tes/{domain}/public"),
            runtime_type: "wordpress".into(),
            php_version: None,
            proxy_port: None,
            ssl_mode: "none".into(),
            dns_provider_id: None,
            ssl_expires_at: None,
            php_settings: serde_json::json!({}),
            status: "active".into(),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn derives_valid_db_user_and_matches_parent_site() {
        assert_eq!(
            derive_db_user("wp_teswp_webmu_dev_1446b6"),
            "u_teswp_webmu_dev_1446b6"
        );
        assert_eq!(derive_db_user("tesnode"), "u_tesnode");

        let t_id = Uuid::new_v4();
        let def_t = Uuid::new_v4();
        let sites = vec![
            dummy_site("teswp.webmu.dev", t_id),
            dummy_site("tesnode.webmu.dev", t_id),
        ];
        assert_eq!(
            match_site_and_tenant(
                "wp_teswp_webmu_dev_371d66",
                Some("teswp.webmu.dev"),
                &sites,
                def_t
            ),
            (t_id, Some(sites[0].id))
        );
        assert_eq!(
            match_site_and_tenant("tesnode", None, &sites, def_t),
            (t_id, Some(sites[1].id))
        );
        assert_eq!(
            match_site_and_tenant("wp_qawp_qa_webmu_de_f5500c", None, &sites, def_t),
            (def_t, None)
        );
    }
}
