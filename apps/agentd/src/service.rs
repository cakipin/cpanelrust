use crate::gateway::SecurityGateway;
use docker_engine::{validate_compose, DockerManager};
use proto::v1::{
    agent_service_server::AgentService, AgentResultCode, ChangeDatabasePasswordRequest,
    ChangeDatabasePasswordResponse, CollectSecuritySignalsRequest, CollectSecuritySignalsResponse,
    ConfigurePanelDomainRequest, ConfigurePanelDomainResponse, ConfigureSshPortRequest,
    ConfigureSshPortResponse, ContainerActionRequest, ContainerActionResponse, ContainerMsg,
    DbQueryRowMsg, DbTableStatMsg, DeleteSftpUserRequest, DeleteSftpUserResponse,
    DeleteSiteRequest, DeleteSiteResponse, DeployComposeRequest, DeployComposeResponse, DiskMetric,
    DropDatabaseRequest, DropDatabaseResponse, ExecuteBackupRequest, ExecuteBackupResponse,
    ExportDatabaseRequest, ExportDatabaseResponse, FileChmodRequest, FileChmodResponse,
    FileCompressRequest, FileCompressResponse, FileCopyRequest, FileCopyResponse,
    FileDeleteRequest, FileDeleteResponse, FileEntryMsg, FileExtractRequest, FileExtractResponse,
    FileListRequest, FileListResponse, FileMkdirRequest, FileMkdirResponse, FileReadRequest,
    FileReadResponse, FileRenameRequest, FileRenameResponse, FileWriteRequest, FileWriteResponse,
    GetAgentInfoRequest, GetAgentInfoResponse, GetHostMetricsRequest, GetHostMetricsResponse,
    GetSiteLogsRequest, GetSiteLogsResponse, GetSiteVhostRequest, GetSiteVhostResponse,
    ImportCustomCertificateRequest, ImportDatabaseDumpRequest, ImportDatabaseDumpResponse,
    ImportDatabaseRequest, ImportDatabaseResponse, InspectDatabaseRequest, InspectDatabaseResponse,
    InstallPhpVersionRequest, InstallPhpVersionResponse, InstallSiteAppRequest,
    InstallSiteAppResponse, IssueCertificateRequest, IssueCertificateResponse,
    ListContainersRequest, ListContainersResponse, ListPhpVersionsRequest, ListPhpVersionsResponse,
    ListServicesRequest, ListServicesResponse, ManageVpnRequest, ManageVpnResponse,
    OptimizeDatabaseRequest, OptimizeDatabaseResponse, PingRequest, PingResponse,
    ProvisionDatabaseRequest, ProvisionDatabaseResponse, ProvisionSftpUserRequest,
    ProvisionSftpUserResponse, ProvisionSiteRequest, ProvisionSiteResponse, QueryDatabaseRequest,
    QueryDatabaseResponse, RestartServiceRequest, RestartServiceResponse, RestoreBackupRequest,
    RestoreBackupResponse, ServiceStatusMsg, SiteRuntimeActionRequest, SiteRuntimeActionResponse,
    SiteRuntimeStatusRequest, SiteRuntimeStatusResponse, SshAttackerMsg, SuspiciousIpMsg,
    SyncCronRequest,
    SyncCronResponse, SyncFirewallRulesRequest, SyncFirewallRulesResponse, SyncSiteSecurityRequest,
    SyncSiteSecurityResponse, SyncSshKeysRequest, SyncSshKeysResponse, SyncWafAndIpsRequest,
    SyncWafAndIpsResponse, UpdateSiteVhostRequest, UpdateSiteVhostResponse, ValidateComposeRequest,
    ValidateComposeResponse,
};
use proxy_mgr::{install_app, AppInstallSpec, NginxManager, SiteProvisionSpec};
use std::{path::PathBuf, sync::Arc};
use sys_os::firewall::FwRuleSpec;
use tonic::{transport::server::UdsConnectInfo, Request, Response, Status};

pub struct AgentRpcService {
    gateway: Arc<SecurityGateway>,
    config_base: PathBuf,
    dry_run: bool,
}

impl AgentRpcService {
    pub fn new(gateway: Arc<SecurityGateway>, config_base: PathBuf, dry_run: bool) -> Self {
        Self {
            gateway,
            config_base,
            dry_run,
        }
    }

    fn peer_uid<T>(req: &Request<T>) -> Option<u32> {
        req.extensions()
            .get::<UdsConnectInfo>()
            .and_then(|c| c.peer_cred)
            .map(|p| p.uid())
    }

    fn site_root(&self, tenant: &str, domain: &str) -> Result<PathBuf, Box<Status>> {
        domain::site::validate_tenant_name(tenant)
            .map_err(|e| Box::new(Status::invalid_argument(e.to_string())))?;
        domain::site::validate_domain(domain)
            .map_err(|e| Box::new(Status::invalid_argument(e.to_string())))?;
        let base = if self.dry_run {
            self.config_base.join("www")
        } else {
            PathBuf::from("/var/www")
        };
        Ok(base.join(tenant).join(domain).join("public"))
    }
}

#[tonic::async_trait]
impl AgentService for AgentRpcService {
    async fn get_agent_info(
        &self,
        req: Request<GetAgentInfoRequest>,
    ) -> Result<Response<GetAgentInfoResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        Ok(Response::new(GetAgentInfoResponse {
            code: AgentResultCode::Succeeded as i32,
            version: env!("CARGO_PKG_VERSION").into(),
            protocol_min: 1,
            protocol_max: 1,
            capabilities: vec![
                "get_agent_info".into(),
                "get_host_metrics".into(),
                "ping".into(),
                "provision_site".into(),
                "delete_site".into(),
                "issue_certificate".into(),
                "import_custom_certificate".into(),
                "sync_site_security".into(),
                "get_site_vhost".into(),
                "update_site_vhost".into(),
                "get_site_logs".into(),
                "file_ops".into(),
                "sync_cron".into(),
                "sync_firewall".into(),
                "sync_ssh_keys".into(),
                "list_services".into(),
                "restart_service".into(),
                "install_site_app".into(),
                "provision_database".into(),
                "drop_database".into(),
            ],
        }))
    }

    async fn get_host_metrics(
        &self,
        req: Request<GetHostMetricsRequest>,
    ) -> Result<Response<GetHostMetricsResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        let m = sys_os::metrics::collect_host_metrics().await;
        Ok(Response::new(GetHostMetricsResponse {
            code: AgentResultCode::Succeeded as i32,
            hostname: m.hostname,
            os: m.os,
            uptime_secs: m.uptime_secs,
            cpu_percent: m.cpu_percent,
            cpu_count: m.cpu_count,
            mem_used: m.mem_used,
            mem_total: m.mem_total,
            load_one: m.load[0],
            load_five: m.load[1],
            load_fifteen: m.load[2],
            disks: m
                .disks
                .into_iter()
                .map(|d| DiskMetric {
                    mount: d.mount,
                    total: d.total,
                    available: d.available,
                })
                .collect(),
        }))
    }

    async fn ping(&self, req: Request<PingRequest>) -> Result<Response<PingResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        Ok(Response::new(PingResponse {
            code: AgentResultCode::Succeeded as i32,
            server_unix_ms: SecurityGateway::now_ms(),
        }))
    }

    async fn provision_site(
        &self,
        req: Request<ProvisionSiteRequest>,
    ) -> Result<Response<ProvisionSiteResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        let mut ini: Vec<(String, String)> = r
            .php_ini_values
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        ini.sort_by(|a, b| a.0.cmp(&b.0));
        let spec = SiteProvisionSpec {
            tenant_name: r.tenant_name.clone(),
            domain: r.domain.clone(),
            doc_root: r.doc_root.clone(),
            runtime_type: r.runtime_type.clone(),
            php_version: (!r.php_version.is_empty()).then(|| r.php_version.clone()),
            proxy_port: (r.proxy_port > 0).then_some(r.proxy_port),
            ssl_enabled: r.ssl_enabled,
            php_ini_values: ini,
        };
        let files = mgr
            .provision_site(&spec)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        if let Ok(root) = self.site_root(&r.tenant_name, &r.domain) {
            if !root.join("logo.png").exists() {
                let _ = proxy_mgr::branded_templates::write_brand_logo(&root);
            }
            let port = if r.proxy_port > 0 { r.proxy_port } else { 3000 };
            let starters: Vec<(&str, String)> = match r.runtime_type.as_str() {
                "wordpress" => {
                    let welcome = proxy_mgr::branded_templates::render_branded_welcome_html(
                        &r.domain,
                        "WordPress",
                        "Siap Instalasi",
                    );
                    vec![
                        (
                            "wp-config.php",
                            format!(
                                "<?php\n// Auto-generated by CPanelRust for {}\ndefine('DB_NAME', 'wp_{}');\ndefine('DB_USER', '{}');\ndefine('DB_HOST', '127.0.0.1');\ndefine('WP_DEBUG', false);\n",
                                r.domain, r.tenant_name, r.tenant_name
                            ),
                        ),
                        (
                            "index.php",
                            format!(
                                "<?php\nheader('Content-Type: text/html; charset=utf-8');\n?>\n{welcome}"
                            ),
                        ),
                    ]
                }
                "php" => {
                    let welcome = proxy_mgr::branded_templates::render_branded_welcome_html(
                        &r.domain,
                        "PHP-FPM",
                        "Dedicated Pool",
                    );
                    vec![(
                        "index.php",
                        format!(
                            "<?php\nif (($_SERVER['REQUEST_URI'] ?? '/') === '/healthz') {{\n    header('Content-Type: application/json; charset=utf-8');\n    echo json_encode(['status' => 'ok', 'runtime' => 'php', 'domain' => '{}', 'php_version' => PHP_VERSION]);\n    exit;\n}}\nheader('Content-Type: text/html; charset=utf-8');\n?>\n{welcome}",
                            r.domain
                        ),
                    )]
                }
                "nodejs" => vec![
                    (
                        "index.html",
                        proxy_mgr::branded_templates::render_branded_welcome_html(
                            &r.domain,
                            "Node.js",
                            "Auto-Start Systemd",
                        ),
                    ),
                    (
                        "package.json",
                        format!(
                            "{{\n  \"name\": \"{}\",\n  \"version\": \"1.0.0\",\n  \"main\": \"server.js\",\n  \"scripts\": {{ \"start\": \"node server.js\" }}\n}}\n",
                            r.domain.replace('.', "-")
                        ),
                    ),
                    (
                        "server.js",
                        format!(
                            "const http = require('http');\nconst port = process.env.PORT || {};\nhttp.createServer((req, res) => {{\n  res.writeHead(200, {{ 'Content-Type': 'text/plain' }});\n  res.end('CPanelRust Node.js — {}\\n');\n}}).listen(port, '127.0.0.1', () => console.log('Listening on ' + port));\n",
                            port, r.domain
                        ),
                    ),
                ],
                "rust" => vec![
                    (
                        "index.html",
                        proxy_mgr::branded_templates::render_branded_welcome_html(
                            &r.domain,
                            "Rust",
                            "Siap Deploy Binary",
                        ),
                    ),
                    (
                        "Cargo.toml",
                        format!(
                            "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                            r.domain.replace(['.', '-'], "_")
                        ),
                    ),
                    (
                        "src/main.rs",
                        format!(
                            "use std::io::{{Read, Write}};\nuse std::net::TcpListener;\n\nfn main() {{\n    let port = std::env::var(\"PORT\").unwrap_or_else(|_| \"{}\".into());\n    let listener = TcpListener::bind(format!(\"127.0.0.1:{{port}}\")).expect(\"bind\");\n    for mut stream in listener.incoming().flatten() {{\n        let mut buf = [0u8; 512];\n        let _ = stream.read(&mut buf);\n        let _ = stream.write_all(b\"HTTP/1.1 200 OK\\r\\nContent-Type: text/plain\\r\\n\\r\\nCPanelRust Rust App - {}!\");\n    }}\n}}\n",
                            port, r.domain
                        ),
                    ),
                ],
                "python" => vec![
                    (
                        "index.html",
                        proxy_mgr::branded_templates::render_branded_welcome_html(
                            &r.domain,
                            "Python 3",
                            "Auto-Start Systemd",
                        ),
                    ),
                    (
                        "requirements.txt",
                        "# Tambahkan dependensi Python (fastapi/uvicorn/flask)\n".into(),
                    ),
                    (
                        "app.py",
                        format!(
                            "import os\nfrom http.server import BaseHTTPRequestHandler, HTTPServer\n\nclass Handler(BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200)\n        self.end_headers()\n        self.wfile.write(b'CPanelRust Python App - {}\\n')\n\nif __name__ == '__main__':\n    port = int(os.environ.get('PORT', '{}'))\n    HTTPServer(('127.0.0.1', port), Handler).serve_forever()\n",
                            r.domain, port
                        ),
                    ),
                ],
                "static" => vec![(
                    "index.html",
                    proxy_mgr::branded_templates::render_branded_welcome_html(
                        &r.domain,
                        "Static HTML/CSS/JS",
                        "Nginx HTTP/2",
                    ),
                )],
                _ => vec![(
                    "index.html",
                    proxy_mgr::branded_templates::render_branded_welcome_html(
                        &r.domain,
                        "Reverse Proxy",
                        "Menunggu Upstream Port",
                    ),
                )],
            };
            for (fname, body) in starters {
                if !root.join(fname).exists() {
                    let _ = sys_os::files::write_file(&root, fname, &body);
                }
            }
        }
        Ok(Response::new(ProvisionSiteResponse {
            code: AgentResultCode::Succeeded as i32,
            written_files: files
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            message: "provisioned".into(),
        }))
    }

    async fn delete_site(
        &self,
        req: Request<DeleteSiteRequest>,
    ) -> Result<Response<DeleteSiteResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        let php = (!r.php_version.is_empty()).then_some(r.php_version.as_str());
        let www_base = if self.dry_run {
            self.config_base.join("www")
        } else {
            PathBuf::from("/var/www")
        };
        let site_dir = std::fs::read_dir(&www_base).ok().and_then(|rd| {
            rd.flatten().find_map(|entry| {
                let t = entry.file_name().to_string_lossy().to_string();
                if domain::site::validate_tenant_name(&t).is_ok() {
                    let cand = entry.path().join(&r.domain);
                    if cand.is_dir() {
                        return Some(cand);
                    }
                }
                None
            })
        });
        mgr.delete_site(&r.domain, php, site_dir.as_deref())
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(DeleteSiteResponse {
            code: AgentResultCode::Succeeded as i32,
            message: "deleted".into(),
        }))
    }

    async fn issue_certificate(
        &self,
        req: Request<IssueCertificateRequest>,
    ) -> Result<Response<IssueCertificateResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let tok = (!r.dns_api_token.is_empty()).then_some(r.dns_api_token.as_str());
        let cert = proxy_mgr::acme::issue_certificate(
            &self.config_base,
            &r.domain,
            &r.ssl_mode,
            tok,
            self.dry_run,
        )
        .await
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(IssueCertificateResponse {
            code: AgentResultCode::Succeeded as i32,
            cert_path: cert.cert_path,
            key_path: cert.key_path,
            expires_in_days: cert.expires_in_days,
            message: "issued".into(),
        }))
    }

    async fn import_custom_certificate(
        &self,
        req: Request<ImportCustomCertificateRequest>,
    ) -> Result<Response<IssueCertificateResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let cert = proxy_mgr::acme::import_custom_certificate(
            &self.config_base,
            &r.domain,
            &r.cert_pem,
            &r.key_pem,
            &r.chain_pem,
        )
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(IssueCertificateResponse {
            code: AgentResultCode::Succeeded as i32,
            cert_path: cert.cert_path,
            key_path: cert.key_path,
            expires_in_days: cert.expires_in_days,
            message: "imported".into(),
        }))
    }

    async fn sync_site_security(
        &self,
        req: Request<SyncSiteSecurityRequest>,
    ) -> Result<Response<SyncSiteSecurityResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        mgr.sync_site_security(
            &r.domain,
            r.basic_auth_enabled,
            &r.basic_auth_user,
            &r.basic_auth_hash,
            &r.blocked_ips,
            &r.blocked_bots,
        )
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(SyncSiteSecurityResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn get_site_vhost(
        &self,
        req: Request<GetSiteVhostRequest>,
    ) -> Result<Response<GetSiteVhostResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        let vhost_content = mgr
            .read_vhost(&r.domain)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(GetSiteVhostResponse {
            code: AgentResultCode::Succeeded as i32,
            vhost_content,
        }))
    }

    async fn update_site_vhost(
        &self,
        req: Request<UpdateSiteVhostRequest>,
    ) -> Result<Response<UpdateSiteVhostResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        mgr.update_vhost(&r.domain, &r.vhost_content)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(UpdateSiteVhostResponse {
            code: AgentResultCode::Succeeded as i32,
            message: "updated".into(),
        }))
    }

    async fn get_site_logs(
        &self,
        req: Request<GetSiteLogsRequest>,
    ) -> Result<Response<GetSiteLogsResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = NginxManager::new(self.config_base.clone(), self.dry_run);
        let lines = usize::try_from(r.lines).unwrap_or(200);
        let (log_path, content) = mgr
            .read_site_log(&r.tenant_name, &r.domain, &r.log_type, lines)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(GetSiteLogsResponse {
            code: AgentResultCode::Succeeded as i32,
            log_path,
            content,
        }))
    }

    async fn file_list(
        &self,
        req: Request<FileListRequest>,
    ) -> Result<Response<FileListResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        let owner = format!("{}:{}", r.tenant_name, r.tenant_name);
        let entries = sys_os::files::list_dir(&root, &r.rel_path)
            .map_err(|e| Status::permission_denied(e.to_string()))?
            .into_iter()
            .map(|e| FileEntryMsg {
                name: e.name,
                is_dir: e.is_dir,
                size: e.size,
                owner: owner.clone(),
                permissions: e.permissions,
                modified_at: e.modified_at,
            })
            .collect();
        Ok(Response::new(FileListResponse {
            code: AgentResultCode::Succeeded as i32,
            entries,
        }))
    }

    async fn file_read(
        &self,
        req: Request<FileReadRequest>,
    ) -> Result<Response<FileReadResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        let content = sys_os::files::read_file(&root, &r.rel_path)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileReadResponse {
            code: AgentResultCode::Succeeded as i32,
            content,
        }))
    }

    async fn file_write(
        &self,
        req: Request<FileWriteRequest>,
    ) -> Result<Response<FileWriteResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::write_file(&root, &r.rel_path, &r.content)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileWriteResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_delete(
        &self,
        req: Request<FileDeleteRequest>,
    ) -> Result<Response<FileDeleteResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::delete_entry(&root, &r.rel_path)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileDeleteResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_mkdir(
        &self,
        req: Request<FileMkdirRequest>,
    ) -> Result<Response<FileMkdirResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::create_dir(&root, &r.rel_path)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileMkdirResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_rename(
        &self,
        req: Request<FileRenameRequest>,
    ) -> Result<Response<FileRenameResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::rename_entry(&root, &r.from_rel, &r.to_rel)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileRenameResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_copy(
        &self,
        req: Request<FileCopyRequest>,
    ) -> Result<Response<FileCopyResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::copy_entry(&root, &r.from_rel, &r.to_rel)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileCopyResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_chmod(
        &self,
        req: Request<FileChmodRequest>,
    ) -> Result<Response<FileChmodResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::chmod_entry(&root, &r.rel_path, r.mode)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileChmodResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_compress(
        &self,
        req: Request<FileCompressRequest>,
    ) -> Result<Response<FileCompressResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::compress_entry(&root, &r.source_rel, &r.archive_rel)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileCompressResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn file_extract(
        &self,
        req: Request<FileExtractRequest>,
    ) -> Result<Response<FileExtractResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        sys_os::files::extract_entry(&root, &r.archive_rel, &r.dest_rel)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(FileExtractResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn sync_cron(
        &self,
        req: Request<SyncCronRequest>,
    ) -> Result<Response<SyncCronResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let pairs: Vec<(String, String)> = r
            .jobs
            .iter()
            .map(|j| (j.schedule.clone(), j.command.clone()))
            .collect();
        sys_os::cron::sync_tenant_cron(&self.config_base, &r.tenant_name, &pairs, self.dry_run)
            .map_err(Status::invalid_argument)?;
        Ok(Response::new(SyncCronResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn sync_firewall_rules(
        &self,
        req: Request<SyncFirewallRulesRequest>,
    ) -> Result<Response<SyncFirewallRulesResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let specs: Vec<FwRuleSpec> = r
            .rules
            .iter()
            .map(|x| FwRuleSpec {
                action: x.action.clone(),
                protocol: x.protocol.clone(),
                port: x.port,
                source_cidr: x.source_cidr.clone(),
            })
            .collect();
        sys_os::firewall::sync_firewall_rules(&self.config_base, &specs, self.dry_run)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(SyncFirewallRulesResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn sync_ssh_keys(
        &self,
        req: Request<SyncSshKeysRequest>,
    ) -> Result<Response<SyncSshKeysResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        sys_os::firewall::sync_ssh_keys(&self.config_base, &r.public_keys, self.dry_run)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(SyncSshKeysResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn validate_compose(
        &self,
        req: Request<ValidateComposeRequest>,
    ) -> Result<Response<ValidateComposeResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let spec = validate_compose(&r.tenant_name, &r.compose_yaml)
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(ValidateComposeResponse {
            code: AgentResultCode::Succeeded as i32,
            services: spec.services.into_keys().collect(),
        }))
    }

    async fn deploy_compose(
        &self,
        req: Request<DeployComposeRequest>,
    ) -> Result<Response<DeployComposeResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = DockerManager::new();
        let ids = mgr
            .deploy_compose(
                &self.config_base,
                &r.tenant_name,
                &r.project_name,
                &r.compose_yaml,
                self.dry_run,
            )
            .await
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(DeployComposeResponse {
            code: AgentResultCode::Succeeded as i32,
            container_ids: ids,
        }))
    }

    async fn list_containers(
        &self,
        req: Request<ListContainersRequest>,
    ) -> Result<Response<ListContainersResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = DockerManager::new();
        let tf = (!r.tenant_name.is_empty()).then_some(r.tenant_name.as_str());
        let list = mgr
            .list_containers(tf)
            .await
            .map_err(|e| Status::unavailable(e.to_string()))?;
        Ok(Response::new(ListContainersResponse {
            code: AgentResultCode::Succeeded as i32,
            containers: list
                .into_iter()
                .map(|c| ContainerMsg {
                    id: c.id,
                    name: c.name,
                    image: c.image,
                    state: c.state,
                    status: c.status,
                    tenant: c.tenant,
                    project: c.project,
                })
                .collect(),
        }))
    }

    async fn container_action(
        &self,
        req: Request<ContainerActionRequest>,
    ) -> Result<Response<ContainerActionResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let mgr = DockerManager::new();
        let tf = (!r.tenant_name.is_empty()).then_some(r.tenant_name.as_str());
        mgr.container_action(&r.container_id, &r.action, tf)
            .await
            .map_err(|e| Status::permission_denied(e.to_string()))?;
        Ok(Response::new(ContainerActionResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn list_services(
        &self,
        req: Request<ListServicesRequest>,
    ) -> Result<Response<ListServicesResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        const SERVICES: [&str; 6] = [
            "nginx",
            "php-fpm",
            "postgresql",
            "mariadb",
            "redis",
            "docker",
        ];
        let services = SERVICES
            .iter()
            .map(|&name| {
                if self.dry_run {
                    ServiceStatusMsg {
                        name: name.into(),
                        status: "active".into(),
                        detail: "dry-run managed".into(),
                    }
                } else {
                    let unit = resolve_systemd_unit(name);
                    let st = std::process::Command::new("systemctl")
                        .args(["is-active", &unit])
                        .output()
                        .ok()
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "inactive".into());
                    ServiceStatusMsg {
                        name: name.into(),
                        status: st,
                        detail: unit,
                    }
                }
            })
            .collect();
        Ok(Response::new(ListServicesResponse {
            code: AgentResultCode::Succeeded as i32,
            services,
        }))
    }

    async fn restart_service(
        &self,
        req: Request<RestartServiceRequest>,
    ) -> Result<Response<RestartServiceResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let svc = r.service_name.trim();
        if !crate::php_mgr::is_allowed_service(svc) {
            return Err(Status::invalid_argument("service tidak ada di allowlist"));
        }
        let action = match r.action.trim() {
            "" | "restart" => "restart",
            "start" => "start",
            "stop" => "stop",
            _ => {
                return Err(Status::invalid_argument(
                    "action harus start, stop, atau restart",
                ))
            }
        };
        if action == "stop" && matches!(svc, "nginx" | "postgresql") {
            return Err(Status::invalid_argument(
                "service kritis (nginx/postgresql) tidak boleh dihentikan agar panel tetap aktif",
            ));
        }
        if self.dry_run {
            return Ok(Response::new(RestartServiceResponse {
                code: AgentResultCode::Succeeded as i32,
                message: format!("{svc} {action}ed (dry-run)"),
            }));
        }
        let unit = resolve_systemd_unit(svc);
        let out = std::process::Command::new("systemctl")
            .args([action, &unit])
            .output()
            .map_err(|e| Status::internal(e.to_string()))?;
        if !out.status.success() {
            return Err(Status::internal(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        Ok(Response::new(RestartServiceResponse {
            code: AgentResultCode::Succeeded as i32,
            message: format!("{unit} {action} berhasil"),
        }))
    }

    async fn provision_database(
        &self,
        req: Request<ProvisionDatabaseRequest>,
    ) -> Result<Response<ProvisionDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let sql = crate::dbprov::provision_sql(engine, &r.db_name, &r.db_user, &r.db_password)
            .map_err(Status::invalid_argument)?;
        if !self.dry_run {
            crate::dbprov::run_sql(engine, &sql).map_err(Status::internal)?;
        }
        Ok(Response::new(ProvisionDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn drop_database(
        &self,
        req: Request<DropDatabaseRequest>,
    ) -> Result<Response<DropDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let sql = crate::dbprov::drop_sql(engine, &r.db_name, &r.db_user)
            .map_err(Status::invalid_argument)?;
        if !self.dry_run {
            crate::dbprov::run_sql(engine, &sql).map_err(Status::internal)?;
        }
        Ok(Response::new(DropDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
        }))
    }

    async fn list_php_versions(
        &self,
        req: Request<ListPhpVersionsRequest>,
    ) -> Result<Response<ListPhpVersionsResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        Ok(Response::new(ListPhpVersionsResponse {
            code: AgentResultCode::Succeeded as i32,
            versions: crate::php_mgr::list_php_versions(self.dry_run),
        }))
    }

    async fn install_php_version(
        &self,
        req: Request<InstallPhpVersionRequest>,
    ) -> Result<Response<InstallPhpVersionResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let msg = crate::php_mgr::install_php_version(r.version.trim(), self.dry_run)
            .map_err(Status::internal)?;
        Ok(Response::new(InstallPhpVersionResponse {
            code: AgentResultCode::Succeeded as i32,
            message: msg,
        }))
    }

    async fn configure_panel_domain(
        &self,
        req: Request<ConfigurePanelDomainRequest>,
    ) -> Result<Response<ConfigurePanelDomainResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let domain = r.domain.trim().to_lowercase();
        let email = r.email.trim().to_string();
        let nginx = NginxManager::new(self.config_base.clone(), self.dry_run);
        let (ssl_issued, message) =
            tokio::task::spawn_blocking(move || nginx.configure_panel_domain(&domain, &email))
                .await
                .map_err(|e| Status::internal(format!("join error: {e}")))?
                .map_err(Status::invalid_argument)?;
        Ok(Response::new(ConfigurePanelDomainResponse {
            code: AgentResultCode::Succeeded as i32,
            ssl_issued,
            message,
        }))
    }

    async fn provision_sftp_user(
        &self,
        req: Request<ProvisionSftpUserRequest>,
    ) -> Result<Response<ProvisionSftpUserResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let username = r.username.clone();
        let password = r.password.clone();
        let home_dir = r.home_dir.clone();
        let dry_run = self.dry_run;
        let message = tokio::task::spawn_blocking(move || {
            crate::sftp_mgr::provision_sftp_user(&username, &password, &home_dir, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(ProvisionSftpUserResponse {
            code: AgentResultCode::Succeeded as i32,
            message,
        }))
    }

    async fn delete_sftp_user(
        &self,
        req: Request<DeleteSftpUserRequest>,
    ) -> Result<Response<DeleteSftpUserResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let username = r.username.clone();
        let dry_run = self.dry_run;
        let message = tokio::task::spawn_blocking(move || {
            crate::sftp_mgr::delete_sftp_user(&username, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(DeleteSftpUserResponse {
            code: AgentResultCode::Succeeded as i32,
            message,
        }))
    }

    async fn inspect_database(
        &self,
        req: Request<InspectDatabaseRequest>,
    ) -> Result<Response<InspectDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let dry_run = self.dry_run;
        let (total_size_bytes, tables) = tokio::task::spawn_blocking(move || {
            crate::dbprov::inspect_database(engine, &db_name, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::internal)?;
        Ok(Response::new(InspectDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
            total_size_bytes,
            tables: tables
                .into_iter()
                .map(|t| DbTableStatMsg {
                    name: t.name,
                    rows: t.rows,
                    size_bytes: t.size_bytes,
                    engine: t.engine,
                })
                .collect(),
        }))
    }

    async fn optimize_database(
        &self,
        req: Request<OptimizeDatabaseRequest>,
    ) -> Result<Response<OptimizeDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let dry_run = self.dry_run;
        let (tables_optimized, message) = tokio::task::spawn_blocking(move || {
            crate::dbprov::optimize_database(engine, &db_name, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::internal)?;
        Ok(Response::new(OptimizeDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
            tables_optimized,
            message,
        }))
    }

    async fn export_database(
        &self,
        req: Request<ExportDatabaseRequest>,
    ) -> Result<Response<ExportDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let dry_run = self.dry_run;
        let sql_dump = tokio::task::spawn_blocking(move || {
            crate::dbprov::export_database(engine, &db_name, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::internal)?;
        Ok(Response::new(ExportDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
            sql_dump,
        }))
    }

    async fn import_database(
        &self,
        req: Request<ImportDatabaseRequest>,
    ) -> Result<Response<ImportDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let db_user = r.db_user.clone();
        let db_password = r.db_password.clone();
        let sql_script = r.sql_script.clone();
        let dry_run = self.dry_run;
        let (bytes_imported, message) = tokio::task::spawn_blocking(move || {
            crate::dbprov::import_database(
                engine,
                &db_name,
                &db_user,
                &db_password,
                &sql_script,
                dry_run,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(ImportDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
            bytes_imported,
            message,
        }))
    }

    async fn import_database_dump(
        &self,
        req: Request<ImportDatabaseDumpRequest>,
    ) -> Result<Response<ImportDatabaseDumpResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let db_user = r.db_user.clone();
        let db_password = r.db_password.clone();
        let staged_path = r.staged_path.clone();
        let clean_before_import = r.clean_before_import;
        let dry_run = self.dry_run;
        let stage_root = if dry_run {
            self.config_base.join("tmp-imports")
        } else {
            PathBuf::from(crate::dbprov::IMPORT_STAGE_DIR)
        };
        let (sql_bytes_imported, compressed, message) = tokio::task::spawn_blocking(move || {
            crate::dbprov::import_database_dump(
                engine,
                &db_name,
                &db_user,
                &db_password,
                &staged_path,
                &stage_root,
                clean_before_import,
                dry_run,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(ImportDatabaseDumpResponse {
            code: AgentResultCode::Succeeded as i32,
            sql_bytes_imported,
            compressed,
            message,
        }))
    }

    async fn change_database_password(
        &self,
        req: Request<ChangeDatabasePasswordRequest>,
    ) -> Result<Response<ChangeDatabasePasswordResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_user = r.db_user.clone();
        let new_password = r.new_password.clone();
        let dry_run = self.dry_run;
        let message = tokio::task::spawn_blocking(move || {
            crate::dbprov::change_database_password(engine, &db_user, &new_password, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(ChangeDatabasePasswordResponse {
            code: AgentResultCode::Succeeded as i32,
            message,
        }))
    }

    async fn query_database(
        &self,
        req: Request<QueryDatabaseRequest>,
    ) -> Result<Response<QueryDatabaseResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let engine = crate::dbprov::Engine::parse(&r.engine).map_err(Status::invalid_argument)?;
        let db_name = r.db_name.clone();
        let db_user = r.db_user.clone();
        let db_password = r.db_password.clone();
        let sql = r.sql.clone();
        let max_rows = if r.max_rows == 0 { 100 } else { r.max_rows };
        let dry_run = self.dry_run;
        let res = tokio::task::spawn_blocking(move || {
            crate::dbprov::query_database(
                engine,
                &db_name,
                &db_user,
                &db_password,
                &sql,
                max_rows,
                dry_run,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(QueryDatabaseResponse {
            code: AgentResultCode::Succeeded as i32,
            columns: res.columns,
            rows: res
                .rows
                .into_iter()
                .map(|values| DbQueryRowMsg { values })
                .collect(),
            truncated: res.truncated,
            elapsed_ms: res.elapsed_ms,
            message: res.message,
        }))
    }

    async fn install_site_app(
        &self,
        req: Request<InstallSiteAppRequest>,
    ) -> Result<Response<InstallSiteAppResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let root = self.site_root(&r.tenant_name, &r.domain).map_err(|e| *e)?;
        let spec = AppInstallSpec {
            domain: r.domain.clone(),
            preset: r.preset.trim().to_lowercase(),
            site_root: root,
            overwrite: r.overwrite,
            run_post_install: r.run_post_install,
            db_name: r.db_name.clone(),
            db_user: r.db_user.clone(),
            db_password: r.db_password.clone(),
            db_host: r.db_host.clone(),
        };
        let outcome = install_app(&spec, &self.config_base, self.dry_run)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(InstallSiteAppResponse {
            code: AgentResultCode::Succeeded as i32,
            preset: outcome.preset,
            files_created: outcome.files_created,
            message: outcome.message,
        }))
    }

    async fn sync_waf_and_ips(
        &self,
        req: Request<SyncWafAndIpsRequest>,
    ) -> Result<Response<SyncWafAndIpsResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let spec = sys_os::security_suite::WafConfigSpec {
            enabled: r.enabled,
            block_sqli: r.block_sqli,
            block_xss: r.block_xss,
            block_lfi: r.block_lfi,
            block_scanners: r.block_scanners,
            rate_limit_login: r.rate_limit_login,
            rate_limit_rpm: r.rate_limit_rpm,
        };
        let msg = sys_os::security_suite::sync_waf_and_ips(
            &self.config_base,
            self.dry_run,
            &spec,
            &r.banned_ips,
        )
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
        Ok(Response::new(SyncWafAndIpsResponse {
            code: AgentResultCode::Succeeded as i32,
            message: msg,
        }))
    }

    async fn manage_vpn(
        &self,
        req: Request<ManageVpnRequest>,
    ) -> Result<Response<ManageVpnResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        if r.action == "gen_keypair" {
            let (priv_k, pub_k) = sys_os::security_suite::vpn_generate_keypair(self.dry_run)
                .map_err(|e| Status::internal(e.to_string()))?;
            let st = sys_os::security_suite::vpn_status(self.dry_run);
            return Ok(Response::new(ManageVpnResponse {
                code: AgentResultCode::Succeeded as i32,
                installed: st.installed,
                active: st.active,
                interface_name: st.interface_name,
                listen_port: st.listen_port,
                subnet: st.subnet,
                server_public_key: st.server_public_key,
                active_peers: st.active_peers,
                generated_private_key: priv_k,
                generated_public_key: pub_k,
                detail: st.detail,
            }));
        }
        let st = match r.action.as_str() {
            "status" => sys_os::security_suite::vpn_status(self.dry_run),
            "enable" | "disable" => {
                let peers: Vec<sys_os::security_suite::VpnPeerSpec> = r
                    .peers
                    .iter()
                    .map(|p| sys_os::security_suite::VpnPeerSpec {
                        name: p.name.clone(),
                        public_key: p.public_key.clone(),
                        allowed_ip: p.allowed_ip.clone(),
                    })
                    .collect();
                sys_os::security_suite::vpn_apply(self.dry_run, r.action == "enable", &peers)
                    .map_err(|e| Status::internal(e.to_string()))?
            }
            _ => return Err(Status::invalid_argument("invalid_vpn_action")),
        };
        Ok(Response::new(ManageVpnResponse {
            code: AgentResultCode::Succeeded as i32,
            installed: st.installed,
            active: st.active,
            interface_name: st.interface_name,
            listen_port: st.listen_port,
            subnet: st.subnet,
            server_public_key: st.server_public_key,
            active_peers: st.active_peers,
            generated_private_key: String::new(),
            generated_public_key: String::new(),
            detail: st.detail,
        }))
    }

    async fn execute_backup(
        &self,
        req: Request<ExecuteBackupRequest>,
    ) -> Result<Response<ExecuteBackupResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let spec = crate::backup_mgr::BackupExecSpec {
            target_type: r.target_type.clone(),
            endpoint: r.endpoint.clone(),
            access_key_id: r.access_key_id.clone(),
            secret_access_key: r.secret_access_key.clone(),
            retention_days: r.retention_days,
            mariadb_dbs: r.mariadb_dbs.clone(),
            postgres_dbs: r.postgres_dbs.clone(),
            db_manifest_json: r.db_manifest_json.clone(),
        };
        let dry = self.dry_run;
        let out =
            tokio::task::spawn_blocking(move || crate::backup_mgr::execute_backup(dry, &spec))
                .await
                .map_err(|e| Status::internal(e.to_string()))?
                .map_err(Status::internal)?;
        Ok(Response::new(ExecuteBackupResponse {
            code: AgentResultCode::Succeeded as i32,
            size_bytes: out.size_bytes,
            sha256: out.sha256,
            archive_name: out.archive_name,
            message: out.message,
        }))
    }

    async fn restore_backup(
        &self,
        req: Request<RestoreBackupRequest>,
    ) -> Result<Response<RestoreBackupResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let spec = crate::backup_mgr::BackupRestoreSpec {
            target_type: r.target_type.clone(),
            endpoint: r.endpoint.clone(),
            access_key_id: r.access_key_id.clone(),
            secret_access_key: r.secret_access_key.clone(),
            archive_name: r.archive_name.clone(),
            expected_sha256: r.expected_sha256.clone(),
        };
        let dry = self.dry_run;
        let out =
            tokio::task::spawn_blocking(move || crate::backup_mgr::restore_backup(dry, &spec))
                .await
                .map_err(|e| Status::internal(e.to_string()))?
                .map_err(Status::internal)?;
        Ok(Response::new(RestoreBackupResponse {
            code: AgentResultCode::Succeeded as i32,
            message: out.message,
            db_manifest_json: out.db_manifest_json,
            restored_mariadb_dbs: out.restored_mariadb_dbs,
            restored_postgres_dbs: out.restored_postgres_dbs,
            discovered_configs: out
                .discovered_configs
                .into_iter()
                .map(|c| proto::v1::RestoredDbConfig {
                    engine: c.engine,
                    db_name: c.db_name,
                    db_user: c.db_user,
                    password: c.password,
                    domain: c.domain,
                })
                .collect(),
        }))
    }

    async fn collect_security_signals(
        &self,
        req: Request<CollectSecuritySignalsRequest>,
    ) -> Result<Response<CollectSecuritySignalsResponse>, Status> {
        let uid = Self::peer_uid(&req);
        self.gateway
            .verify(uid, req.get_ref().envelope.as_ref())
            .map_err(|e| *e)?;
        let dry = self.dry_run;
        let sig = tokio::task::spawn_blocking(move || crate::sec_scan::collect_signals(dry))
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(CollectSecuritySignalsResponse {
            code: AgentResultCode::Succeeded as i32,
            ufw_active: sig.ufw_active,
            ssh_failed_24h: sig.ssh_failed_24h,
            top_suspicious_ips: sig
                .top_suspicious_ips
                .into_iter()
                .map(|s| SuspiciousIpMsg {
                    ip: s.ip,
                    hits_403: s.hits_403,
                    hits_404: s.hits_404,
                    hits_5xx: s.hits_5xx,
                    sample_uri: s.sample_uri,
                })
                .collect(),
            suspicious_files: sig.suspicious_files,
            world_writable_paths: sig.world_writable_paths,
            open_listening_ports: sig.open_listening_ports,
            ssh_password_auth_enabled: sig.ssh_password_auth_enabled,
            top_ssh_attackers: sig
                .top_ssh_attackers
                .into_iter()
                .map(|a| SshAttackerMsg {
                    ip: a.ip,
                    failed_attempts: a.failed_attempts,
                })
                .collect(),
        }))
    }

    async fn configure_ssh_port(
        &self,
        req: Request<ConfigureSshPortRequest>,
    ) -> Result<Response<ConfigureSshPortResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let new_port =
            u16::try_from(r.new_port).map_err(|_| Status::invalid_argument("invalid_new_port"))?;
        let old_port =
            u16::try_from(r.old_port).map_err(|_| Status::invalid_argument("invalid_old_port"))?;
        let base = self.config_base.clone();
        let dry_run = self.dry_run;
        let message = tokio::task::spawn_blocking(move || {
            sys_os::security_suite::configure_ssh_port(&base, dry_run, new_port, old_port)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(ConfigureSshPortResponse {
            code: AgentResultCode::Succeeded as i32,
            active_port: u32::from(new_port),
            message,
        }))
    }

    async fn site_runtime_status(
        &self,
        req: Request<SiteRuntimeStatusRequest>,
    ) -> Result<Response<SiteRuntimeStatusResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let domain = r.domain.clone();
        let doc_root = r.doc_root.clone();
        let runtime_type = r.runtime_type.clone();
        let proxy_port = r.proxy_port;
        let dry_run = self.dry_run;
        let res = tokio::task::spawn_blocking(move || {
            crate::runtime_ops::get_runtime_status(&domain, &doc_root, &runtime_type, dry_run)
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(SiteRuntimeStatusResponse {
            code: AgentResultCode::Succeeded as i32,
            service_name: res.service_name,
            active_state: res.active_state,
            proxy_port,
            has_package_json: res.has_package_json,
            message: res.message,
        }))
    }

    async fn site_runtime_action(
        &self,
        req: Request<SiteRuntimeActionRequest>,
    ) -> Result<Response<SiteRuntimeActionResponse>, Status> {
        let uid = Self::peer_uid(&req);
        let r = req.get_ref();
        self.gateway
            .verify(uid, r.envelope.as_ref())
            .map_err(|e| *e)?;
        let site_id = r.site_id.clone();
        let domain = r.domain.clone();
        let doc_root = r.doc_root.clone();
        let runtime_type = r.runtime_type.clone();
        let action = r.action.clone();
        let dry_run = self.dry_run;
        let res = tokio::task::spawn_blocking(move || {
            crate::runtime_ops::execute_runtime_action(
                &site_id,
                &domain,
                &doc_root,
                &runtime_type,
                &action,
                dry_run,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("join error: {e}")))?
        .map_err(Status::invalid_argument)?;
        Ok(Response::new(SiteRuntimeActionResponse {
            code: AgentResultCode::Succeeded as i32,
            action: res.action,
            active_state: res.active_state,
            output: res.output,
            message: res.message,
        }))
    }
}

fn resolve_systemd_unit(name: &str) -> String {
    if name == "php-fpm" {
        const CANDIDATES: [&str; 8] = [
            "php8.5-fpm",
            "php8.4-fpm",
            "php8.3-fpm",
            "php8.2-fpm",
            "php8.1-fpm",
            "php8.0-fpm",
            "php7.4-fpm",
            "php5.6-fpm",
        ];
        for cand in CANDIDATES {
            let active = std::process::Command::new("systemctl")
                .args(["is-active", "--quiet", cand])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if active {
                return cand.to_string();
            }
        }
        for cand in CANDIDATES {
            let sys_unit = format!("/lib/systemd/system/{cand}.service");
            let etc_unit = format!("/etc/systemd/system/{cand}.service");
            if std::path::Path::new(&sys_unit).exists() || std::path::Path::new(&etc_unit).exists()
            {
                return cand.to_string();
            }
        }
    } else if name == "redis" {
        let sys_unit = "/lib/systemd/system/redis-server.service";
        if std::path::Path::new(sys_unit).exists() {
            return "redis-server".to_string();
        }
    }
    name.to_string()
}
