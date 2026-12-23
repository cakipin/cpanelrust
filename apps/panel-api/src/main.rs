mod admin;
mod agent_client;
mod ai_audit;
mod alerts;
mod auth;
mod baas;
mod backup_cron;
mod backup_sync;
mod cloudflare;
mod config;
mod db_dump;
mod docker;
mod error;
mod file_mgr;
mod hosting;
mod ratelimit;
mod security_suite;
mod session;
mod site_installer;
mod site_runtime;
mod site_sec;
mod sites;
mod state;
mod system;
mod worker;

use axum::{
    http::{header, HeaderValue},
    middleware,
    routing::{get, post},
    Json, Router,
};
use state::AppState;
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status":"ok"}))
}

async fn readyz(
    axum::extract::State(st): axum::extract::State<AppState>,
) -> Result<Json<serde_json::Value>, error::ApiError> {
    sqlx_ping(&st).await?;
    Ok(Json(serde_json::json!({"status":"ready"})))
}

async fn sqlx_ping(st: &AppState) -> Result<(), error::ApiError> {
    db::repo::count_users(&st.pool).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cfg = config::Config::from_env()?;
    let key = config::load_or_create_master_key(&cfg.master_key_file)?;
    let pool = db::connect(&cfg.database_url).await?;
    if cfg.run_migrations {
        db::migrate(&pool).await?;
    }
    let _ = db::jobs::recover_stale_jobs(&pool).await?;
    let bind = cfg.bind.clone();
    let initial_panel_origin = db::repo::get_instance_settings(&pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|(k, _)| k == "panel_domain")
        .map(|(_, v)| v.trim().to_lowercase())
        .filter(|v| !v.is_empty())
        .map(|dom| format!("https://{dom}"));
    let state = AppState {
        pool,
        key: Arc::new(key),
        cfg: Arc::new(cfg),
        dynamic_panel_origin: Arc::new(tokio::sync::RwLock::new(initial_panel_origin)),
        metrics_history: Arc::new(tokio::sync::RwLock::new(
            std::collections::VecDeque::with_capacity(state::METRICS_HISTORY_CAPACITY),
        )),
    };
    worker::spawn_recovery_loop(
        state.pool.clone(),
        state.cfg.agent_socket_path.clone(),
        state.key.clone(),
    );

    {
        let sock = state.cfg.agent_socket_path.clone();
        let buf = state.metrics_history.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(30));
            loop {
                ticker.tick().await;
                if let Ok(m) = agent_client::get_host_metrics(sock.clone()).await {
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let sample = state::MetricSample {
                        ts,
                        cpu_percent: m.cpu_percent,
                        mem_used: m.mem_used,
                        mem_total: m.mem_total,
                        load_one: m.load_one,
                    };
                    let mut guard = buf.write().await;
                    if guard.len() >= state::METRICS_HISTORY_CAPACITY {
                        guard.pop_front();
                    }
                    guard.push_back(sample);
                }
            }
        });
    }

    let api = Router::new()
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/totp/enroll", post(auth::totp_enroll))
        .route("/auth/totp/verify", post(auth::totp_verify))
        .route("/me", get(auth::me))
        .route("/system/stats", get(system::stats))
        .route("/system/stats/history", get(system::stats_history))
        .route("/audit", get(system::audit_list))
        .route("/jobs", get(system::jobs_list))
        .route("/jobs/{id}", get(system::job_get))
        .route(
            "/tenants",
            get(sites::list_tenants).post(sites::create_tenant),
        )
        .route("/sites", get(sites::list_sites).post(sites::create_site))
        .route(
            "/sites/{id}",
            get(sites::get_site).delete(sites::delete_site),
        )
        .route(
            "/sites/{id}/settings",
            axum::routing::patch(sites::update_site_settings),
        )
        .route(
            "/sites/{id}/install-app",
            post(site_installer::install_site_app),
        )
        .route("/sites/{id}/wp-status", get(site_installer::wp_status))
        .route(
            "/sites/{id}/runtime/status",
            get(site_runtime::get_status),
        )
        .route(
            "/sites/{id}/runtime/action",
            post(site_runtime::run_action),
        )
        .route(
            "/sites/{id}/vhost",
            get(site_sec::get_site_vhost).put(site_sec::update_site_vhost),
        )
        .route("/sites/{id}/logs", get(site_sec::get_site_logs))
        .route(
            "/sites/{id}/certificate/issue",
            post(sites::issue_certificate),
        )
        .route(
            "/sites/{id}/certificate/import",
            post(sites::import_certificate),
        )
        .route(
            "/sites/{id}/security",
            get(site_sec::get_site_security).put(site_sec::update_site_security),
        )
        .route(
            "/sites/{id}/ftp-users",
            get(site_sec::list_ftp_users).post(site_sec::create_ftp_user),
        )
        .route(
            "/sites/{id}/ftp-users/{ftp_id}",
            axum::routing::delete(site_sec::delete_ftp_user),
        )
        .route(
            "/sites/{id}/files",
            get(file_mgr::file_list).delete(file_mgr::file_delete),
        )
        .route(
            "/sites/{id}/files/content",
            get(file_mgr::file_read).post(file_mgr::file_write),
        )
        .route("/sites/{id}/files/mkdir", post(file_mgr::file_mkdir))
        .route("/sites/{id}/files/rename", post(file_mgr::file_rename))
        .route("/sites/{id}/files/copy", post(file_mgr::file_copy))
        .route("/sites/{id}/files/chmod", post(file_mgr::file_chmod))
        .route("/sites/{id}/files/compress", post(file_mgr::file_compress))
        .route("/sites/{id}/files/extract", post(file_mgr::file_extract))
        .route("/sites/{id}/files/download", get(file_mgr::file_download))
        .route(
            "/sites/{id}/crons",
            get(hosting::list_crons).post(hosting::create_cron),
        )
        .route(
            "/sites/{id}/crons/{cron_id}",
            axum::routing::delete(hosting::delete_cron),
        )
        .route(
            "/databases",
            get(hosting::list_databases).post(hosting::create_database),
        )
        .route(
            "/databases/{id}",
            axum::routing::delete(hosting::delete_database),
        )
        .route("/databases/{id}/export", get(hosting::export_database))
        .route("/databases/{id}/import", post(hosting::import_database))
        .route("/databases/{id}/inspect", get(hosting::inspect_database))
        .route("/databases/{id}/optimize", post(hosting::optimize_database))
        .route("/databases/{id}/query", post(hosting::query_database))
        .route(
            "/databases/{id}/password",
            axum::routing::patch(hosting::change_database_password),
        )
        .route("/baas/databases/{db_id}", get(baas::get_by_database))
        .route("/baas/databases/{db_id}/enable", post(baas::enable_baas))
        .route(
            "/baas/projects/{project_id}",
            axum::routing::patch(baas::update_project).delete(baas::delete_project),
        )
        .route(
            "/baas/projects/{project_id}/keys",
            post(baas::create_api_key),
        )
        .route(
            "/baas/projects/{project_id}/keys/{key_id}",
            axum::routing::delete(baas::revoke_api_key),
        )
        .route(
            "/firewall-rules",
            get(hosting::list_firewall).post(hosting::create_firewall),
        )
        .route(
            "/firewall-rules/reset-safe",
            post(hosting::reset_safe_firewall),
        )
        .route(
            "/firewall-rules/{id}",
            axum::routing::delete(hosting::delete_firewall),
        )
        .route(
            "/ssh-keys",
            get(hosting::list_ssh_keys).post(hosting::create_ssh_key),
        )
        .route(
            "/ssh-keys/{id}",
            axum::routing::delete(hosting::delete_ssh_key),
        )
        .route(
            "/container-projects",
            get(docker::list_projects).post(docker::deploy_project),
        )
        .route(
            "/container-projects/validate",
            post(docker::validate_compose),
        )
        .route(
            "/container-projects/{id}",
            axum::routing::delete(docker::delete_project),
        )
        .route("/containers", get(docker::list_containers))
        .route("/containers/{id}/action", post(docker::container_action))
        .route(
            "/registries",
            get(docker::list_registries).post(docker::create_registry),
        )
        .route(
            "/registries/{id}",
            axum::routing::delete(docker::delete_registry),
        )
        .route(
            "/dns-providers",
            get(sites::list_dns_providers).post(sites::create_dns_provider),
        )
        .route(
            "/dns-providers/{id}",
            axum::routing::delete(sites::delete_dns_provider),
        )
        .route(
            "/admin/users",
            get(admin::list_users).post(admin::create_user),
        )
        .route(
            "/admin/users/{id}",
            axum::routing::delete(admin::delete_user),
        )
        .route(
            "/admin/users/{id}/password",
            axum::routing::patch(admin::update_user_password),
        )
        .route(
            "/admin/users/{id}/sites",
            axum::routing::put(admin::update_user_sites),
        )
        .route(
            "/security/waf",
            get(security_suite::get_waf).put(security_suite::update_waf),
        )
        .route("/security/ips/ban", post(security_suite::ban_ip))
        .route(
            "/security/ssh-port",
            axum::routing::put(security_suite::update_ssh_port),
        )
        .route(
            "/security/ips/ban/{id}",
            axum::routing::delete(security_suite::unban_ip),
        )
        .route("/security/vpn", get(security_suite::get_vpn))
        .route("/security/vpn/toggle", post(security_suite::toggle_vpn))
        .route("/security/vpn/peers", post(security_suite::create_vpn_peer))
        .route(
            "/security/vpn/peers/{id}",
            axum::routing::delete(security_suite::delete_vpn_peer),
        )
        .route(
            "/cloudflare/config",
            get(cloudflare::get_config).put(cloudflare::update_config),
        )
        .route("/cloudflare/test", post(cloudflare::test_connection))
        .route(
            "/cloudflare/security-level",
            post(cloudflare::set_security_level),
        )
        .route("/cloudflare/purge-cache", post(cloudflare::purge_cache))
        .route(
            "/security/ai-audit/config",
            get(ai_audit::get_config).put(ai_audit::update_config),
        )
        .route(
            "/security/ai-audit/runs",
            get(ai_audit::list_runs).post(ai_audit::trigger_run),
        )
        .route(
            "/security/ai-audit/runs/{id}",
            axum::routing::delete(ai_audit::delete_run),
        )
        .route("/admin/instance", get(admin::get_instance))
        .route(
            "/admin/instance/settings",
            axum::routing::patch(admin::update_instance_settings),
        )
        .route(
            "/admin/instance/services/{name}/restart",
            post(admin::restart_service),
        )
        .route("/admin/php-versions", get(admin::list_php_versions))
        .route(
            "/admin/php-versions/{ver}/install",
            post(admin::install_php_version),
        )
        .route(
            "/backups/targets",
            get(admin::list_backup_targets).post(admin::create_backup_target),
        )
        .route(
            "/backups/targets/{id}",
            axum::routing::put(admin::update_backup_target).delete(admin::delete_backup_target),
        )
        .route(
            "/backups/runs",
            get(admin::list_backup_runs).post(admin::trigger_backup_run),
        )
        .route(
            "/backups/runs/{id}",
            axum::routing::delete(admin::delete_backup_run),
        )
        .route(
            "/backups/runs/{id}/restore",
            post(admin::restore_backup_run),
        )
        .route(
            "/alerts/channels",
            get(alerts::list_alert_channels).post(alerts::create_alert_channel),
        )
        .route(
            "/alerts/channels/{id}",
            axum::routing::delete(alerts::delete_alert_channel),
        )
        .route(
            "/alerts/channels/{id}/test",
            post(alerts::test_alert_channel),
        )
        .route(
            "/tokens",
            get(alerts::list_api_tokens).post(alerts::create_api_token),
        )
        .route(
            "/tokens/{id}",
            axum::routing::delete(alerts::revoke_api_token),
        )
        .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(1024 * 1024));

    let upload_api = Router::new()
        .route(
            "/databases/{id}/import-dump",
            post(db_dump::import_database_dump),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            db_dump::MAX_DUMP_UPLOAD_BYTES as usize,
        ))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(
            db_dump::MAX_DUMP_UPLOAD_BYTES as usize,
        ));

    let baas_rest = Router::new()
        .route(
            "/baas/v1/{project_id}/{table}",
            get(baas::rest_select)
                .post(baas::rest_insert)
                .patch(baas::rest_update)
                .delete(baas::rest_delete)
                .options(baas::rest_options),
        )
        .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(1024 * 1024));

    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .nest("/api/v1", api.merge(upload_api))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            session::origin_guard,
        ))
        .merge(baas_rest)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            ratelimit::security_headers,
        ))
        .layer(middleware::from_fn(ratelimit::rate_limit))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!(%bind, "panel-api listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
