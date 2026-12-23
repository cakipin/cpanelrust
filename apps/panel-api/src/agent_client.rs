//! Klien gRPC over Unix Domain Socket ke `agentd`.
use hyper_util::rt::TokioIo;
use proto::v1::{
    agent_service_client::AgentServiceClient, ChangeDatabasePasswordRequest,
    CollectSecuritySignalsRequest, CollectSecuritySignalsResponse, ConfigurePanelDomainRequest,
    ConfigureSshPortRequest, ContainerActionRequest, ContainerMsg, CronItemMsg, DbTableStatMsg,
    DeleteSftpUserRequest, DeleteSiteRequest, DeleteSiteResponse, DeployComposeRequest,
    DropDatabaseRequest, ExecuteBackupRequest, ExecuteBackupResponse, ExportDatabaseRequest,
    FileChmodRequest, FileCompressRequest, FileCopyRequest, FileDeleteRequest, FileEntryMsg,
    FileExtractRequest, FileListRequest, FileMkdirRequest, FileReadRequest, FileRenameRequest,
    FileWriteRequest, FirewallRuleMsg, GetAgentInfoRequest, GetAgentInfoResponse,
    GetHostMetricsRequest, GetHostMetricsResponse, GetSiteLogsRequest, GetSiteVhostRequest,
    ImportCustomCertificateRequest, ImportDatabaseDumpRequest, ImportDatabaseRequest,
    InspectDatabaseRequest, InstallPhpVersionRequest, InstallSiteAppRequest,
    InstallSiteAppResponse, IssueCertificateRequest, IssueCertificateResponse,
    ListContainersRequest, ListPhpVersionsRequest, ListServicesRequest, ManageVpnRequest,
    ManageVpnResponse, OptimizeDatabaseRequest, PhpVersionStatusMsg, ProvisionDatabaseRequest,
    ProvisionSftpUserRequest, ProvisionSiteRequest, ProvisionSiteResponse, QueryDatabaseRequest,
    QueryDatabaseResponse, RequestEnvelope, RestartServiceRequest, RestoreBackupRequest,
    RestoreBackupResponse, ServiceStatusMsg, SiteRuntimeActionRequest, SiteRuntimeActionResponse,
    SiteRuntimeStatusRequest, SiteRuntimeStatusResponse, SyncCronRequest, SyncFirewallRulesRequest,
    SyncSiteSecurityRequest, SyncSshKeysRequest, SyncWafAndIpsRequest, UpdateSiteVhostRequest,
    ValidateComposeRequest, VpnPeerMsg,
};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::net::UnixStream;
use tonic::transport::{Channel, Endpoint};
use tower::service_fn;
use uuid::Uuid;

fn now_ms() -> i64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(dur.as_millis()).unwrap_or(i64::MAX)
}

fn envelope() -> RequestEnvelope {
    RequestEnvelope {
        protocol_version: 1,
        request_id: Uuid::new_v4().to_string(),
        job_id: String::new(),
        correlation_id: Uuid::new_v4().to_string(),
        host_id: "local".into(),
        tenant_id: String::new(),
        idempotency_key: String::new(),
        deadline_unix_ms: now_ms() + 10_000,
    }
}

async fn connect_uds(sock: PathBuf) -> Result<AgentServiceClient<Channel>, String> {
    let channel = Endpoint::try_from("http://[::]:50051")
        .map_err(|e| e.to_string())?
        .connect_with_connector(service_fn(move |_: tonic::transport::Uri| {
            let p = sock.clone();
            async move {
                let stream = UnixStream::connect(p).await?;
                Ok::<_, std::io::Error>(TokioIo::new(stream))
            }
        }))
        .await
        .map_err(|e| format!("gagal terhubung ke agentd UDS: {e}"))?;
    Ok(AgentServiceClient::new(channel))
}

pub async fn get_agent_info(sock: PathBuf) -> Result<GetAgentInfoResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .get_agent_info(GetAgentInfoRequest {
            envelope: Some(envelope()),
        })
        .await
        .map_err(|e| format!("agentd get_agent_info gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn get_host_metrics(sock: PathBuf) -> Result<GetHostMetricsResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .get_host_metrics(GetHostMetricsRequest {
            envelope: Some(envelope()),
        })
        .await
        .map_err(|e| format!("agentd get_host_metrics gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn provision_site(
    sock: PathBuf,
    mut req: ProvisionSiteRequest,
) -> Result<ProvisionSiteResponse, String> {
    let mut client = connect_uds(sock).await?;
    req.envelope = Some(envelope());
    let resp = client
        .provision_site(req)
        .await
        .map_err(|e| format!("agentd provision_site gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn delete_site(
    sock: PathBuf,
    domain: String,
    php_version: String,
) -> Result<DeleteSiteResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .delete_site(DeleteSiteRequest {
            envelope: Some(envelope()),
            domain,
            php_version,
        })
        .await
        .map_err(|e| format!("agentd delete_site gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn issue_certificate(
    sock: PathBuf,
    domain: String,
    ssl_mode: String,
    dns_api_token: String,
) -> Result<IssueCertificateResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .issue_certificate(IssueCertificateRequest {
            envelope: Some(envelope()),
            domain,
            ssl_mode,
            dns_api_token,
        })
        .await
        .map_err(|e| format!("agentd issue_certificate gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn import_custom_certificate(
    sock: PathBuf,
    domain: String,
    cert_pem: String,
    key_pem: String,
    chain_pem: String,
) -> Result<IssueCertificateResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .import_custom_certificate(ImportCustomCertificateRequest {
            envelope: Some(envelope()),
            domain,
            cert_pem,
            key_pem,
            chain_pem,
        })
        .await
        .map_err(|e| format!("agentd import_custom_certificate gagal: {e}"))?;
    Ok(resp.into_inner())
}

pub async fn sync_site_security(
    sock: PathBuf,
    domain: String,
    basic_auth_enabled: bool,
    basic_auth_user: String,
    basic_auth_hash: String,
    blocked_ips: Vec<String>,
    blocked_bots: Vec<String>,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .sync_site_security(SyncSiteSecurityRequest {
            envelope: Some(envelope()),
            domain,
            basic_auth_enabled,
            basic_auth_user,
            basic_auth_hash,
            blocked_ips,
            blocked_bots,
        })
        .await
        .map_err(|e| format!("agentd sync_site_security gagal: {e}"))?;
    Ok(())
}

pub async fn get_site_vhost(sock: PathBuf, domain: String) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .get_site_vhost(GetSiteVhostRequest {
            envelope: Some(envelope()),
            domain,
        })
        .await
        .map_err(|e| format!("agentd get_site_vhost gagal: {e}"))?;
    Ok(resp.into_inner().vhost_content)
}

pub async fn update_site_vhost(
    sock: PathBuf,
    domain: String,
    vhost_content: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .update_site_vhost(UpdateSiteVhostRequest {
            envelope: Some(envelope()),
            domain,
            vhost_content,
        })
        .await
        .map_err(|e| format!("agentd update_site_vhost gagal: {e}"))?;
    Ok(())
}

pub async fn get_site_logs(
    sock: PathBuf,
    tenant: String,
    domain: String,
    log_type: String,
    lines: u32,
) -> Result<(String, String), String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .get_site_logs(GetSiteLogsRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            log_type,
            lines,
        })
        .await
        .map_err(|e| format!("agentd get_site_logs gagal: {e}"))?;
    let inner = resp.into_inner();
    Ok((inner.log_path, inner.content))
}

pub async fn file_list(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
) -> Result<Vec<FileEntryMsg>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .file_list(FileListRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
        })
        .await
        .map_err(|e| format!("agentd file_list gagal: {e}"))?;
    Ok(resp.into_inner().entries)
}

pub async fn file_read(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .file_read(FileReadRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
        })
        .await
        .map_err(|e| format!("agentd file_read gagal: {e}"))?;
    Ok(resp.into_inner().content)
}

pub async fn file_write(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
    content: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_write(FileWriteRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
            content,
        })
        .await
        .map_err(|e| format!("agentd file_write gagal: {e}"))?;
    Ok(())
}

pub async fn file_delete(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_delete(FileDeleteRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
        })
        .await
        .map_err(|e| format!("agentd file_delete gagal: {e}"))?;
    Ok(())
}

pub async fn file_mkdir(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_mkdir(FileMkdirRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
        })
        .await
        .map_err(|e| format!("agentd file_mkdir gagal: {e}"))?;
    Ok(())
}

pub async fn file_rename(
    sock: PathBuf,
    tenant: String,
    domain: String,
    from_rel: String,
    to_rel: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_rename(FileRenameRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            from_rel,
            to_rel,
        })
        .await
        .map_err(|e| format!("agentd file_rename gagal: {e}"))?;
    Ok(())
}

pub async fn file_copy(
    sock: PathBuf,
    tenant: String,
    domain: String,
    from_rel: String,
    to_rel: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_copy(FileCopyRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            from_rel,
            to_rel,
        })
        .await
        .map_err(|e| format!("agentd file_copy gagal: {e}"))?;
    Ok(())
}

pub async fn file_chmod(
    sock: PathBuf,
    tenant: String,
    domain: String,
    rel_path: String,
    mode: u32,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_chmod(FileChmodRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            rel_path,
            mode,
        })
        .await
        .map_err(|e| format!("agentd file_chmod gagal: {e}"))?;
    Ok(())
}

pub async fn file_compress(
    sock: PathBuf,
    tenant: String,
    domain: String,
    source_rel: String,
    archive_rel: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_compress(FileCompressRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            source_rel,
            archive_rel,
        })
        .await
        .map_err(|e| format!("agentd file_compress gagal: {e}"))?;
    Ok(())
}

pub async fn file_extract(
    sock: PathBuf,
    tenant: String,
    domain: String,
    archive_rel: String,
    dest_rel: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .file_extract(FileExtractRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            domain,
            archive_rel,
            dest_rel,
        })
        .await
        .map_err(|e| format!("agentd file_extract gagal: {e}"))?;
    Ok(())
}

pub async fn sync_cron(
    sock: PathBuf,
    tenant: String,
    jobs: Vec<(String, String)>,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    let msgs = jobs
        .into_iter()
        .map(|(schedule, command)| CronItemMsg { schedule, command })
        .collect();
    client
        .sync_cron(SyncCronRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            jobs: msgs,
        })
        .await
        .map_err(|e| format!("agentd sync_cron gagal: {e}"))?;
    Ok(())
}

pub async fn sync_firewall_rules(sock: PathBuf, rules: Vec<FirewallRuleMsg>) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .sync_firewall_rules(SyncFirewallRulesRequest {
            envelope: Some(envelope()),
            rules,
        })
        .await
        .map_err(|e| format!("agentd sync_firewall_rules gagal: {e}"))?;
    Ok(())
}

pub async fn sync_ssh_keys(sock: PathBuf, public_keys: Vec<String>) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .sync_ssh_keys(SyncSshKeysRequest {
            envelope: Some(envelope()),
            public_keys,
        })
        .await
        .map_err(|e| format!("agentd sync_ssh_keys gagal: {e}"))?;
    Ok(())
}

pub async fn validate_compose(
    sock: PathBuf,
    tenant: String,
    compose_yaml: String,
) -> Result<Vec<String>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .validate_compose(ValidateComposeRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            compose_yaml,
        })
        .await
        .map_err(|e| e.message().to_string())?;
    Ok(resp.into_inner().services)
}

pub async fn deploy_compose(
    sock: PathBuf,
    tenant: String,
    project_name: String,
    compose_yaml: String,
) -> Result<Vec<String>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .deploy_compose(DeployComposeRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
            project_name,
            compose_yaml,
        })
        .await
        .map_err(|e| e.message().to_string())?;
    Ok(resp.into_inner().container_ids)
}

pub async fn list_containers(sock: PathBuf, tenant: String) -> Result<Vec<ContainerMsg>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .list_containers(ListContainersRequest {
            envelope: Some(envelope()),
            tenant_name: tenant,
        })
        .await
        .map_err(|e| e.message().to_string())?;
    Ok(resp.into_inner().containers)
}

pub async fn container_action(
    sock: PathBuf,
    container_id: String,
    action: String,
    tenant: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .container_action(ContainerActionRequest {
            envelope: Some(envelope()),
            container_id,
            action,
            tenant_name: tenant,
        })
        .await
        .map_err(|e| e.message().to_string())?;
    Ok(())
}

pub async fn list_services(sock: PathBuf) -> Result<Vec<ServiceStatusMsg>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .list_services(ListServicesRequest {
            envelope: Some(envelope()),
        })
        .await
        .map_err(|e| format!("agentd list_services gagal: {e}"))?;
    Ok(resp.into_inner().services)
}

pub async fn restart_service(
    sock: PathBuf,
    service_name: String,
    action: String,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .restart_service(RestartServiceRequest {
            envelope: Some(envelope()),
            service_name,
            action,
        })
        .await
        .map_err(|e| format!("agentd restart_service gagal: {e}"))?;
    Ok(resp.into_inner().message)
}

pub async fn list_php_versions(sock: PathBuf) -> Result<Vec<PhpVersionStatusMsg>, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .list_php_versions(ListPhpVersionsRequest {
            envelope: Some(envelope()),
        })
        .await
        .map_err(|e| format!("agentd list_php_versions gagal: {}", e.message()))?;
    Ok(resp.into_inner().versions)
}

pub async fn install_php_version(sock: PathBuf, version: String) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .install_php_version(InstallPhpVersionRequest {
            envelope: Some(envelope()),
            version,
        })
        .await
        .map_err(|e| format!("agentd install_php_version gagal: {}", e.message()))?;
    Ok(resp.into_inner().message)
}

pub async fn provision_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
    db_user: String,
    db_password: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .provision_database(ProvisionDatabaseRequest {
            envelope: Some(envelope()),
            engine,
            db_name,
            db_user,
            db_password,
        })
        .await
        .map_err(|e| format!("agentd provision_database gagal: {}", e.message()))?;
    Ok(())
}

pub async fn drop_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
    db_user: String,
) -> Result<(), String> {
    let mut client = connect_uds(sock).await?;
    client
        .drop_database(DropDatabaseRequest {
            envelope: Some(envelope()),
            engine,
            db_name,
            db_user,
        })
        .await
        .map_err(|e| format!("agentd drop_database gagal: {}", e.message()))?;
    Ok(())
}

pub async fn install_site_app(
    sock: PathBuf,
    mut req: InstallSiteAppRequest,
) -> Result<InstallSiteAppResponse, String> {
    req.envelope = Some(envelope());
    let mut client = connect_uds(sock).await?;
    let resp = client
        .install_site_app(req)
        .await
        .map_err(|e| format!("agentd install_site_app gagal: {}", e.message()))?;
    Ok(resp.into_inner())
}

pub async fn configure_panel_domain(
    sock: PathBuf,
    domain: String,
    email: String,
) -> Result<(bool, String), String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(ConfigurePanelDomainRequest {
        envelope: Some(envelope()),
        domain,
        email,
    });
    req.set_timeout(std::time::Duration::from_secs(90));
    let resp = client
        .configure_panel_domain(req)
        .await
        .map_err(|e| format!("agentd configure_panel_domain gagal: {}", e.message()))?
        .into_inner();
    Ok((resp.ssl_issued, resp.message))
}

pub async fn provision_sftp_user(
    sock: PathBuf,
    username: String,
    password: String,
    home_dir: String,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .provision_sftp_user(ProvisionSftpUserRequest {
            envelope: Some(envelope()),
            username,
            password,
            home_dir,
        })
        .await
        .map_err(|e| format!("agentd provision_sftp_user gagal: {}", e.message()))?
        .into_inner();
    Ok(resp.message)
}

pub async fn delete_sftp_user(sock: PathBuf, username: String) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .delete_sftp_user(DeleteSftpUserRequest {
            envelope: Some(envelope()),
            username,
        })
        .await
        .map_err(|e| format!("agentd delete_sftp_user gagal: {}", e.message()))?
        .into_inner();
    Ok(resp.message)
}

pub async fn inspect_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
) -> Result<(i64, Vec<DbTableStatMsg>), String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .inspect_database(InspectDatabaseRequest {
            envelope: Some(envelope()),
            engine,
            db_name,
        })
        .await
        .map_err(|e| format!("agentd inspect_database gagal: {}", e.message()))?
        .into_inner();
    Ok((resp.total_size_bytes, resp.tables))
}

pub async fn optimize_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
) -> Result<(u32, String), String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(OptimizeDatabaseRequest {
        envelope: Some(envelope()),
        engine,
        db_name,
    });
    req.set_timeout(std::time::Duration::from_secs(90));
    let resp = client
        .optimize_database(req)
        .await
        .map_err(|e| format!("agentd optimize_database gagal: {}", e.message()))?
        .into_inner();
    Ok((resp.tables_optimized, resp.message))
}

pub async fn export_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(ExportDatabaseRequest {
        envelope: Some(envelope()),
        engine,
        db_name,
    });
    req.set_timeout(std::time::Duration::from_secs(90));
    let resp = client
        .export_database(req)
        .await
        .map_err(|e| format!("agentd export_database gagal: {}", e.message()))?
        .into_inner();
    Ok(resp.sql_dump)
}

pub async fn import_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
    db_user: String,
    db_password: String,
    sql_script: String,
) -> Result<(u64, String), String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(ImportDatabaseRequest {
        envelope: Some(envelope()),
        engine,
        db_name,
        sql_script,
        db_user,
        db_password,
    });
    req.set_timeout(std::time::Duration::from_secs(90));
    let resp = client
        .import_database(req)
        .await
        .map_err(|e| format!("agentd import_database gagal: {}", e.message()))?
        .into_inner();
    Ok((resp.bytes_imported, resp.message))
}

pub async fn import_database_dump(
    sock: PathBuf,
    engine: String,
    db_name: String,
    db_user: String,
    db_password: String,
    staged_path: String,
    clean_before_import: bool,
) -> Result<(u64, bool, String), String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(ImportDatabaseDumpRequest {
        envelope: Some(envelope()),
        engine,
        db_name,
        db_user,
        db_password,
        staged_path,
        clean_before_import,
    });
    req.set_timeout(std::time::Duration::from_secs(210));
    let resp = client
        .import_database_dump(req)
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();
    Ok((resp.sql_bytes_imported, resp.compressed, resp.message))
}

pub async fn change_database_password(
    sock: PathBuf,
    engine: String,
    db_user: String,
    new_password: String,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .change_database_password(ChangeDatabasePasswordRequest {
            envelope: Some(envelope()),
            engine,
            db_user,
            new_password,
        })
        .await
        .map_err(|e| format!("agentd change_database_password gagal: {}", e.message()))?
        .into_inner();
    Ok(resp.message)
}

pub async fn query_database(
    sock: PathBuf,
    engine: String,
    db_name: String,
    db_user: String,
    db_password: String,
    sql: String,
    max_rows: u32,
) -> Result<QueryDatabaseResponse, String> {
    let mut client = connect_uds(sock).await?;
    let mut req = tonic::Request::new(QueryDatabaseRequest {
        envelope: Some(envelope()),
        engine,
        db_name,
        sql,
        max_rows,
        db_user,
        db_password,
    });
    req.set_timeout(std::time::Duration::from_secs(30));
    let resp = client
        .query_database(req)
        .await
        .map_err(|e| format!("query gagal: {}", e.message()))?
        .into_inner();
    Ok(resp)
}

pub async fn sync_waf_and_ips(
    sock: PathBuf,
    mut req: SyncWafAndIpsRequest,
) -> Result<String, String> {
    let mut client = connect_uds(sock).await?;
    req.envelope = Some(envelope());
    let resp = client
        .sync_waf_and_ips(req)
        .await
        .map_err(|e| format!("sync_waf_and_ips gagal: {}", e.message()))?
        .into_inner();
    Ok(resp.message)
}

pub async fn manage_vpn(
    sock: PathBuf,
    action: String,
    peers: Vec<VpnPeerMsg>,
) -> Result<ManageVpnResponse, String> {
    let mut client = connect_uds(sock).await?;
    let resp = client
        .manage_vpn(ManageVpnRequest {
            envelope: Some(envelope()),
            action,
            peers,
        })
        .await
        .map_err(|e| format!("manage_vpn gagal: {}", e.message()))?
        .into_inner();
    Ok(resp)
}

pub async fn execute_backup(
    sock: PathBuf,
    mut req: ExecuteBackupRequest,
) -> Result<ExecuteBackupResponse, String> {
    let mut client = connect_uds(sock).await?;
    req.envelope = Some(envelope());
    let mut g = tonic::Request::new(req);
    g.set_timeout(std::time::Duration::from_secs(300));
    let resp = client
        .execute_backup(g)
        .await
        .map_err(|e| format!("execute_backup gagal: {}", e.message()))?
        .into_inner();
    Ok(resp)
}

pub async fn restore_backup(
    sock: PathBuf,
    mut req: RestoreBackupRequest,
) -> Result<RestoreBackupResponse, String> {
    let mut client = connect_uds(sock).await?;
    req.envelope = Some(envelope());
    let mut g = tonic::Request::new(req);
    g.set_timeout(std::time::Duration::from_secs(300));
    let resp = client
        .restore_backup(g)
        .await
        .map_err(|e| format!("restore_backup gagal: {}", e.message()))?
        .into_inner();
    Ok(resp)
}

pub async fn collect_security_signals(
    sock: PathBuf,
) -> Result<CollectSecuritySignalsResponse, String> {
    let mut client = connect_uds(sock).await?;
    let mut g = tonic::Request::new(CollectSecuritySignalsRequest {
        envelope: Some(envelope()),
    });
    g.set_timeout(std::time::Duration::from_secs(30));
    let resp = client
        .collect_security_signals(g)
        .await
        .map_err(|e| format!("collect_security_signals gagal: {}", e.message()))?
        .into_inner();
    Ok(resp)
}

pub async fn configure_ssh_port(
    sock: PathBuf,
    new_port: u32,
    old_port: u32,
) -> Result<(u32, String), String> {
    let mut client = connect_uds(sock).await?;
    let mut g = tonic::Request::new(ConfigureSshPortRequest {
        envelope: Some(envelope()),
        new_port,
        old_port,
    });
    g.set_timeout(std::time::Duration::from_secs(30));
    let resp = client
        .configure_ssh_port(g)
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();
    Ok((resp.active_port, resp.message))
}

pub async fn site_runtime_status(
    sock: PathBuf,
    domain: String,
    doc_root: String,
    runtime_type: String,
    proxy_port: u32,
) -> Result<SiteRuntimeStatusResponse, String> {
    let mut client = connect_uds(sock).await?;
    let mut g = tonic::Request::new(SiteRuntimeStatusRequest {
        envelope: Some(envelope()),
        domain,
        doc_root,
        runtime_type,
        proxy_port,
    });
    g.set_timeout(std::time::Duration::from_secs(15));
    let resp = client
        .site_runtime_status(g)
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();
    Ok(resp)
}

pub async fn site_runtime_action(
    sock: PathBuf,
    site_id: String,
    domain: String,
    doc_root: String,
    runtime_type: String,
    action: String,
) -> Result<SiteRuntimeActionResponse, String> {
    let mut client = connect_uds(sock).await?;
    let mut g = tonic::Request::new(SiteRuntimeActionRequest {
        envelope: Some(envelope()),
        site_id,
        domain,
        doc_root,
        runtime_type,
        action,
    });
    g.set_timeout(std::time::Duration::from_secs(110));
    let resp = client
        .site_runtime_action(g)
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();
    Ok(resp)
}
