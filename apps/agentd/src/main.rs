mod backup_mgr;
mod dbprov;
mod gateway;
mod php_mgr;
mod runtime_ops;
mod sec_scan;
mod service;
mod sftp_mgr;

use gateway::SecurityGateway;
use proto::v1::agent_service_server::AgentServiceServer;
use service::AgentRpcService;
use std::{env, os::unix::fs::MetadataExt, path::PathBuf, sync::Arc};
use tokio_stream::wrappers::UnixListenerStream;
use tonic::transport::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let sock_path: PathBuf = env::var("AGENT_SOCKET_PATH")
        .unwrap_or_else(|_| ".dev/agentd.sock".into())
        .into();
    let config_base: PathBuf = env::var("AGENT_CONFIG_BASE")
        .unwrap_or_else(|_| ".dev/etc".into())
        .into();
    let dry_run = env::var("AGENT_DRY_RUN")
        .map(|v| v != "false")
        .unwrap_or(true);
    let listener = sys_os::uds::bind_uds(&sock_path)?;

    let allowed_uid = match env::var("AGENT_ALLOWED_UID") {
        Ok(raw) => raw.parse::<u32>()?,
        Err(_) => std::fs::metadata(&sock_path)?.uid(),
    };

    let gw = Arc::new(SecurityGateway::new(allowed_uid));
    let svc = AgentRpcService::new(gw, config_base.clone(), dry_run);
    tracing::info!(
        socket = %sock_path.display(),
        config_base = %config_base.display(),
        dry_run,
        allowed_uid,
        "agentd UDS gRPC listening"
    );

    Server::builder()
        .add_service(AgentServiceServer::new(svc))
        .serve_with_incoming_shutdown(UnixListenerStream::new(listener), async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
