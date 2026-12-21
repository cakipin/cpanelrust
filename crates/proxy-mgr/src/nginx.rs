use crate::atomic::{atomic_write, ProxyError};
use domain::site::{
    validate_bot_pattern, validate_domain, validate_ip_or_cidr, validate_php_version,
    validate_proxy_port, validate_tenant_name, RuntimeType,
};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

const MAX_VHOST_BYTES: usize = 64 * 1024;
const MAX_LOG_TAIL_BYTES: usize = 256 * 1024;
use templates::{
    render_app_service_unit, render_nginx_vhost, render_php_fpm_pool, render_tenant_slice,
    AppServiceSpec, PhpPoolSpec, TenantSliceSpec, VhostSpec,
};

#[derive(Debug, Clone)]
pub struct SiteProvisionSpec {
    pub tenant_name: String,
    pub domain: String,
    pub doc_root: String,
    pub runtime_type: String,
    pub php_version: Option<String>,
    pub proxy_port: Option<i32>,
    pub ssl_enabled: bool,
    pub php_ini_values: Vec<(String, String)>,
}

pub struct NginxManager {
    pub base_dir: PathBuf,
    pub dry_run: bool,
}

impl NginxManager {
    pub fn new(base_dir: PathBuf, dry_run: bool) -> Self {
        Self { base_dir, dry_run }
    }

    /// Menghasilkan username Linux deterministik & aman per site (`site_<8hex>`).
    pub fn site_os_user(domain: &str) -> String {
        let mut h: u32 = 0x811c_9dc5;
        for b in domain.trim().to_lowercase().as_bytes() {
            h ^= *b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        format!("site_{h:08x}")
    }

    fn site_base_dir(doc_root: &str) -> PathBuf {
        let p = PathBuf::from(doc_root.trim_end_matches('/'));
        if p.file_name().and_then(|n| n.to_str()) == Some("public") {
            p.parent().map(Path::to_path_buf).unwrap_or(p)
        } else {
            p
        }
    }

    fn ensure_site_os_isolation(domain: &str, doc_root: &str) -> String {
        let os_user = Self::site_os_user(domain);
        let site_base = Self::site_base_dir(doc_root);
        let base_str = site_base.to_string_lossy().into_owned();
        let _ = fs::create_dir_all(doc_root);

        let exists = Command::new("id")
            .arg(&os_user)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !exists {
            let _ = Command::new("useradd")
                .args([
                    "-M",
                    "-d",
                    &base_str,
                    "-g",
                    "www-data",
                    "-s",
                    "/usr/sbin/nologin",
                    &os_user,
                ])
                .output();
        }
        // Syarat wajib OpenSSH ChrootDirectory: parent harus root:root 0755
        if let Some(tenant_dir) = site_base.parent() {
            let _ = Command::new("chown")
                .args(["root:root", &tenant_dir.to_string_lossy()])
                .output();
            let _ = Command::new("chmod")
                .args(["0755", &tenant_dir.to_string_lossy()])
                .output();
        }
        let _ = Command::new("chown")
            .args(["root:root", &base_str])
            .output();
        let _ = Command::new("chmod").args(["0755", &base_str]).output();
        let _ = Command::new("chown")
            .args(["-R", &format!("{os_user}:www-data"), doc_root])
            .output();
        let _ = Command::new("chmod").args(["0750", doc_root]).output();
        os_user
    }

    pub fn vhost_path(&self, domain: &str) -> PathBuf {
        self.base_dir
            .join("nginx/sites-enabled")
            .join(format!("{domain}.conf"))
    }

    pub fn pool_path(&self, domain: &str, php_ver: &str) -> PathBuf {
        self.base_dir
            .join(format!("php/{php_ver}/fpm/pool.d/{domain}.conf"))
    }

    pub fn slice_path(&self, tenant: &str) -> PathBuf {
        self.base_dir
            .join(format!("systemd/system/tenant-{tenant}.slice"))
    }

    /// Tulis konfigurasi vhost/PHP-FPM/slice secara atomic + validasi + rollback otomatis bila gagal (`REL-09`).
    pub fn provision_site(&self, spec: &SiteProvisionSpec) -> Result<Vec<PathBuf>, ProxyError> {
        validate_tenant_name(&spec.tenant_name)
            .map_err(|e| ProxyError::Validation(e.to_string()))?;
        validate_domain(&spec.domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        let rt = RuntimeType::parse(&spec.runtime_type)
            .map_err(|e| ProxyError::Validation(e.to_string()))?;

        let php_ver = if rt.is_php_like() {
            let v = spec.php_version.as_deref().unwrap_or("8.3");
            validate_php_version(v).map_err(|e| ProxyError::Validation(e.to_string()))?;
            Some(v.to_string())
        } else {
            None
        };
        let proxy_port = if rt.uses_app_port() {
            let p = spec
                .proxy_port
                .ok_or_else(|| ProxyError::Validation("proxy_port wajib".into()))?;
            Some(validate_proxy_port(p).map_err(|e| ProxyError::Validation(e.to_string()))?)
        } else {
            None
        };

        let cert_dir = self.base_dir.join("cpanelrust/ssl").join(&spec.domain);
        let cert_path = cert_dir.join("fullchain.pem");
        let key_path = cert_dir.join("privkey.pem");
        let mut auto_attached_le = false;
        if !self.dry_run && (!cert_path.exists() || !key_path.exists()) {
            let le_dir = PathBuf::from("/etc/letsencrypt/live").join(&spec.domain);
            let le_cert = le_dir.join("fullchain.pem");
            let le_key = le_dir.join("privkey.pem");
            if le_cert.exists()
                && le_key.exists()
                && std::fs::create_dir_all(&cert_dir).is_ok()
                && std::fs::copy(&le_cert, &cert_path).is_ok()
                && std::fs::copy(&le_key, &key_path).is_ok()
            {
                auto_attached_le = true;
            }
        }
        let has_ssl =
            (spec.ssl_enabled || auto_attached_le) && cert_path.exists() && key_path.exists();

        let site_os_user = if !self.dry_run {
            Some(Self::ensure_site_os_isolation(&spec.domain, &spec.doc_root))
        } else {
            None
        };

        // Siapkan direktori log per-site (isolasi 0750 + file log writable untuk Nginx & PHP-FPM)
        let log_dir = self
            .base_dir
            .join("logs")
            .join(&spec.tenant_name)
            .join(&spec.domain);
        let nginx_access_log = log_dir.join("nginx-access.log");
        let nginx_error_log = log_dir.join("nginx-error.log");
        let php_fpm_error_log = log_dir.join("php-fpm-error.log");
        fs::create_dir_all(&log_dir)?;
        if !self.dry_run {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(
                    self.base_dir.join("logs"),
                    fs::Permissions::from_mode(0o755),
                );
                let _ = fs::set_permissions(
                    self.base_dir.join("logs").join(&spec.tenant_name),
                    fs::Permissions::from_mode(0o755),
                );
                let _ = fs::set_permissions(&log_dir, fs::Permissions::from_mode(0o750));
            }
            for f in [&nginx_access_log, &nginx_error_log, &php_fpm_error_log] {
                if !f.exists() {
                    let _ = fs::OpenOptions::new().create(true).append(true).open(f);
                }
            }
            let _ = Command::new("chown")
                .args(["root:www-data", &log_dir.to_string_lossy()])
                .status();
            let _ = Command::new("chown")
                .args([
                    "www-data:adm",
                    &nginx_access_log.to_string_lossy(),
                    &nginx_error_log.to_string_lossy(),
                ])
                .status();
            if let Some(os_user) = &site_os_user {
                let owner = format!("{os_user}:www-data");
                let _ = Command::new("chown")
                    .args([owner.as_str(), php_fpm_error_log.to_string_lossy().as_ref()])
                    .status();
            }
            let _ = Command::new("chmod")
                .args([
                    "0640",
                    &nginx_access_log.to_string_lossy(),
                    &nginx_error_log.to_string_lossy(),
                    &php_fpm_error_log.to_string_lossy(),
                ])
                .status();
        }

        let mut php_sock = php_ver
            .as_ref()
            .map(|v| format!("/run/php/php{v}-fpm.sock"));

        // Isolasi Dedicated PHP-FPM Pool per site saat live (!dry_run)
        if !self.dry_run {
            if let (Some(ver), Some(os_user)) = (&php_ver, &site_os_user) {
                let sys_pool_dir = PathBuf::from(format!("/etc/php/{ver}/fpm/pool.d"));
                if sys_pool_dir.is_dir() {
                    let dedicated_sock = format!("/run/php/site-{}.sock", spec.domain);
                    let site_base = Self::site_base_dir(&spec.doc_root);
                    let pool_name = format!("site_{}", spec.domain.replace(['.', '-'], "_"));
                    let mut ini_lines = String::new();
                    for (k, v) in &spec.php_ini_values {
                        if k.chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
                            && !v.contains('\n')
                        {
                            ini_lines.push_str(&format!("php_admin_value[{k}] = {v}\n"));
                        }
                    }
                    let sys_pool_body = format!(
                        "[{pool_name}]\n\
user = {os_user}\n\
group = www-data\n\
listen = {dedicated_sock}\n\
listen.owner = www-data\n\
listen.group = www-data\n\
listen.mode = 0660\n\
pm = ondemand\n\
pm.max_children = 4\n\
pm.process_idle_timeout = 15s\n\
php_admin_value[open_basedir] = {}:/tmp\n\
php_admin_flag[log_errors] = on\n\
php_admin_value[error_log] = {}\n\
{ini_lines}",
                        site_base.display(),
                        php_fpm_error_log.display()
                    );
                    let sys_pool_file = sys_pool_dir.join(format!("site-{}.conf", spec.domain));
                    if atomic_write(&sys_pool_file, sys_pool_body.as_bytes(), Some(0o644)).is_ok() {
                        let reload = Command::new("systemctl")
                            .args(["reload", &format!("php{ver}-fpm")])
                            .output();
                        if reload.map(|o| o.status.success()).unwrap_or(false) {
                            php_sock = Some(dedicated_sock);
                        } else {
                            let _ = fs::remove_file(&sys_pool_file);
                        }
                    }
                }
            }
        }

        let vhost_content = render_nginx_vhost(&VhostSpec {
            domain: spec.domain.clone(),
            doc_root: spec.doc_root.clone(),
            runtime_type: rt.as_str().into(),
            php_socket: php_sock.clone(),
            proxy_port,
            ssl_enabled: has_ssl,
            ssl_cert_path: has_ssl.then(|| cert_path.to_string_lossy().into_owned()),
            ssl_key_path: has_ssl.then(|| key_path.to_string_lossy().into_owned()),
            access_log_path: Some(nginx_access_log.to_string_lossy().into_owned()),
            error_log_path: Some(nginx_error_log.to_string_lossy().into_owned()),
        })?;

        let vhost_file = self.vhost_path(&spec.domain);
        let prev_vhost = fs::read(&vhost_file).ok();
        atomic_write(&vhost_file, vhost_content.as_bytes(), Some(0o644))?;

        let mut written = vec![vhost_file.clone()];

        if let (Some(ver), Some(sock)) = (&php_ver, &php_sock) {
            let pool_content = render_php_fpm_pool(&PhpPoolSpec {
                pool_name: spec.domain.replace(['.', '-'], "_"),
                user: spec.tenant_name.clone(),
                group: spec.tenant_name.clone(),
                socket_path: sock.clone(),
                open_basedir: spec.doc_root.clone(),
                max_children: 10,
                php_ini_values: spec.php_ini_values.clone(),
            })?;
            let pool_file = self.pool_path(&spec.domain, ver);
            atomic_write(&pool_file, pool_content.as_bytes(), Some(0o644))?;
            written.push(pool_file);
        }

        let slice_file = self.slice_path(&spec.tenant_name);
        if !slice_file.exists() {
            let slice_content = render_tenant_slice(&TenantSliceSpec {
                slice_name: spec.tenant_name.clone(),
                cpu_quota_percent: 100,
                memory_max_mb: 1024,
                tasks_max: 128,
            })?;
            atomic_write(&slice_file, slice_content.as_bytes(), Some(0o644))?;
            written.push(slice_file);
        }

        if let Err(err) = self.validate_vhost(&vhost_file) {
            Self::rollback_file(&vhost_file, prev_vhost);
            return Err(err);
        }
        if matches!(
            rt,
            RuntimeType::NodeJs | RuntimeType::Rust | RuntimeType::Python
        ) {
            if let Some(port) = proxy_port {
                let exec_start = match rt {
                    RuntimeType::NodeJs => "/usr/bin/node server.js",
                    RuntimeType::Rust => "./target/release/app",
                    RuntimeType::Python => "/usr/bin/python3 app.py",
                    _ => "",
                };
                let unit_name = format!("site-{}.service", spec.domain);
                let unit_path = self.base_dir.join(format!("systemd/system/{unit_name}"));
                let run_user = if self.dry_run {
                    spec.tenant_name.clone()
                } else {
                    "www-data".into()
                };
                let unit_body = render_app_service_unit(&AppServiceSpec {
                    domain: spec.domain.clone(),
                    runtime_type: rt.as_str().into(),
                    user: run_user,
                    working_dir: spec.doc_root.clone(),
                    port,
                    exec_start: exec_start.into(),
                })?;
                atomic_write(&unit_path, unit_body.as_bytes(), Some(0o644))?;
                written.push(unit_path);
                if !self.dry_run {
                    let sys_unit = PathBuf::from("/etc/systemd/system").join(&unit_name);
                    if atomic_write(&sys_unit, unit_body.as_bytes(), Some(0o644)).is_ok() {
                        let _ = Command::new("systemctl").arg("daemon-reload").output();
                        if matches!(rt, RuntimeType::NodeJs | RuntimeType::Python) {
                            let _ = Command::new("systemctl")
                                .args(["enable", "--now", &unit_name])
                                .output();
                        }
                    }
                }
            }
        }
        Ok(written)
    }

    pub fn read_vhost(&self, domain: &str) -> Result<String, ProxyError> {
        validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        let p = self.vhost_path(domain);
        if p.exists() {
            Ok(fs::read_to_string(p)?)
        } else {
            Ok(String::new())
        }
    }

    pub fn update_vhost(&self, domain: &str, content: &str) -> Result<(), ProxyError> {
        validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        if content.trim().is_empty() || content.contains('\0') {
            return Err(ProxyError::Validation(
                "konten vhost wajib diisi dan bebas null byte".into(),
            ));
        }
        if content.len() > MAX_VHOST_BYTES {
            return Err(ProxyError::Validation(
                "konten vhost melebihi batas 64 KB".into(),
            ));
        }
        let vhost = self.vhost_path(domain);
        let prev = fs::read(&vhost).ok();
        atomic_write(&vhost, content.as_bytes(), Some(0o644))?;
        if let Err(err) = self.validate_vhost(&vhost) {
            Self::rollback_file(&vhost, prev);
            return Err(err);
        }
        if !self.dry_run {
            let out = Command::new("nginx").args(["-s", "reload"]).output()?;
            if !out.status.success() {
                Self::rollback_file(&vhost, prev);
                return Err(ProxyError::SyntaxValidation(
                    String::from_utf8_lossy(&out.stderr).into_owned(),
                ));
            }
        }
        Ok(())
    }

    pub fn read_site_log(
        &self,
        tenant_name: &str,
        domain: &str,
        log_type: &str,
        max_lines: usize,
    ) -> Result<(String, String), ProxyError> {
        validate_tenant_name(tenant_name).map_err(|e| ProxyError::Validation(e.to_string()))?;
        validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        let filename = match log_type {
            "nginx_access" => "nginx-access.log",
            "nginx_error" => "nginx-error.log",
            "php_fpm_error" => "php-fpm-error.log",
            _ => {
                return Err(ProxyError::Validation("log_type tidak diizinkan".into()));
            }
        };
        let path = self
            .base_dir
            .join("logs")
            .join(tenant_name)
            .join(domain)
            .join(filename);
        if !path.exists() {
            return Ok((path.display().to_string(), String::new()));
        }
        let mut f = fs::File::open(&path)?;
        let len = f.metadata()?.len();
        let tail_u64 = u64::try_from(MAX_LOG_TAIL_BYTES).unwrap_or(u64::MAX);
        if len > tail_u64 {
            f.seek(SeekFrom::End(-(tail_u64 as i64)))?;
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)?;
        let text = String::from_utf8_lossy(&buf);
        let limit = max_lines.clamp(1, 500);
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(limit);
        Ok((path.display().to_string(), lines[start..].join("\n")))
    }

    /// Sinkronisasi Basic Auth (`.htpasswd` 0640) & snippet Nginx IP/Bot Blocker per site.
    pub fn sync_site_security(
        &self,
        domain: &str,
        basic_auth_enabled: bool,
        basic_auth_user: &str,
        basic_auth_hash: &str,
        blocked_ips: &[String],
        blocked_bots: &[String],
    ) -> Result<(), ProxyError> {
        validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        for ip in blocked_ips {
            validate_ip_or_cidr(ip).map_err(|e| ProxyError::Validation(e.to_string()))?;
        }
        for bot in blocked_bots {
            validate_bot_pattern(bot).map_err(|e| ProxyError::Validation(e.to_string()))?;
        }

        let htpasswd_path = self
            .base_dir
            .join("cpanelrust/htpasswd")
            .join(format!("{domain}.htpasswd"));
        let mut snippet = format!("# Managed Per-Site Security for {domain}\n");
        if basic_auth_enabled {
            let user = basic_auth_user.trim();
            if user.is_empty()
                || !user
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            {
                return Err(ProxyError::Validation("basic_auth_user tidak valid".into()));
            }
            if !basic_auth_hash.trim().is_empty() {
                let line = format!("{user}:{}\n", basic_auth_hash.trim());
                atomic_write(&htpasswd_path, line.as_bytes(), Some(0o640))?;
            }
            snippet.push_str("auth_basic \"Restricted Area\";\n");
            snippet.push_str(&format!(
                "auth_basic_user_file {};\n",
                htpasswd_path.display()
            ));
        } else if htpasswd_path.exists() {
            let _ = fs::remove_file(&htpasswd_path);
        }

        for ip in blocked_ips {
            snippet.push_str(&format!("deny {};\n", ip.trim()));
        }
        if !blocked_bots.is_empty() {
            let escaped: Vec<String> = blocked_bots
                .iter()
                .map(|b| b.trim().replace('.', "\\."))
                .collect();
            snippet.push_str(&format!(
                "if ($http_user_agent ~* \"({})\") {{ return 403; }}\n",
                escaped.join("|")
            ));
        }

        let snippet_path = self
            .base_dir
            .join("nginx/snippets")
            .join(format!("security-{domain}.conf"));
        let prev_snippet = fs::read(&snippet_path).ok();
        atomic_write(&snippet_path, snippet.as_bytes(), Some(0o644))?;
        if !self.dry_run {
            let test = Command::new("nginx").arg("-t").output()?;
            if !test.status.success() {
                Self::rollback_file(&snippet_path, prev_snippet);
                return Err(ProxyError::SyntaxValidation(
                    String::from_utf8_lossy(&test.stderr).into_owned(),
                ));
            }
            let _ = Command::new("systemctl").args(["reload", "nginx"]).output();
        }
        Ok(())
    }

    pub fn delete_site(
        &self,
        domain: &str,
        php_version: Option<&str>,
        site_dir: Option<&Path>,
    ) -> Result<(), ProxyError> {
        validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
        let vhost = self.vhost_path(domain);
        if vhost.exists() {
            fs::remove_file(vhost)?;
        }
        if let Some(ver) = php_version {
            if validate_php_version(ver).is_ok() {
                let pool = self.pool_path(domain, ver);
                if pool.exists() {
                    fs::remove_file(pool)?;
                }
                if !self.dry_run {
                    let sys_pool =
                        PathBuf::from(format!("/etc/php/{ver}/fpm/pool.d/site-{domain}.conf"));
                    if sys_pool.exists() {
                        let _ = fs::remove_file(&sys_pool);
                        let _ = Command::new("systemctl")
                            .args(["reload", &format!("php{ver}-fpm")])
                            .output();
                    }
                }
            }
        }
        if !self.dry_run {
            let os_user = Self::site_os_user(domain);
            let _ = Command::new("pkill").args(["-9", "-u", &os_user]).output();
            let _ = Command::new("userdel").args(["-f", &os_user]).output();
        }
        let ssl_dir = self.base_dir.join("cpanelrust/ssl").join(domain);
        if ssl_dir.exists() {
            fs::remove_dir_all(&ssl_dir)?;
        }
        let unit_name = format!("site-{domain}.service");
        let local_unit = self.base_dir.join(format!("systemd/system/{unit_name}"));
        if local_unit.exists() {
            let _ = fs::remove_file(&local_unit);
        }
        if !self.dry_run {
            let sys_unit = PathBuf::from("/etc/systemd/system").join(&unit_name);
            if sys_unit.exists() {
                let _ = Command::new("systemctl")
                    .args(["disable", "--now", &unit_name])
                    .output();
                let _ = fs::remove_file(&sys_unit);
                let _ = Command::new("systemctl").arg("daemon-reload").output();
            }
        }
        if let Some(dir) = site_dir {
            // SEC-T04: pastikan path berakhir persis dengan nama domain tervalidasi
            if dir.file_name().and_then(|n| n.to_str()) == Some(domain) && dir.exists() {
                fs::remove_dir_all(dir)?;
            }
        }
        if !self.dry_run {
            let test = Command::new("nginx").arg("-t").output()?;
            if test.status.success() {
                let _ = Command::new("systemctl").args(["reload", "nginx"]).output();
            }
        }
        Ok(())
    }

    fn validate_vhost(&self, vhost_file: &Path) -> Result<(), ProxyError> {
        let raw = fs::read_to_string(vhost_file)?;
        if !Self::balanced_braces(&raw) {
            return Err(ProxyError::SyntaxValidation(
                "kurung kurawal tidak seimbang".into(),
            ));
        }
        if !self.dry_run {
            let out = Command::new("nginx").arg("-t").output()?;
            if !out.status.success() {
                return Err(ProxyError::SyntaxValidation(
                    String::from_utf8_lossy(&out.stderr).into_owned(),
                ));
            }
            let _ = Command::new("systemctl").args(["reload", "nginx"]).output();
        }
        Ok(())
    }

    fn balanced_braces(s: &str) -> bool {
        let mut depth: i32 = 0;
        for ch in s.chars() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                _ => {}
            }
        }
        depth == 0 && s.contains("server {")
    }

    /// Konfigurasi otomatis Nginx + SSL Let's Encrypt untuk custom domain Panel.
    /// Fail-safe: menyimpan backup `panel.conf` sebelumnya dan melakukan rollback otomatis
    /// bila validasi Nginx atau penerbitan Certbot gagal.
    pub fn configure_panel_domain(
        &self,
        domain: &str,
        email: &str,
    ) -> Result<(bool, String), String> {
        let dom = domain.trim().to_lowercase();
        if dom.len() < 3
            || dom.len() > 253
            || !dom.contains('.')
            || dom.starts_with('.')
            || dom.ends_with('.')
            || dom.starts_with('-')
            || dom.ends_with('-')
            || dom.contains("..")
            || !dom
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        {
            return Err("invalid_panel_domain".into());
        }
        let mail = if email.trim().is_empty() {
            format!("admin@{dom}")
        } else {
            email.trim().to_lowercase()
        };
        if mail.len() > 254
            || !mail.contains('@')
            || !mail
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-' | '@'))
        {
            return Err("invalid_ssl_email".into());
        }
        if self.dry_run {
            return Ok((
                true,
                format!("dry-run: SSL Let's Encrypt aktif untuk https://{dom}"),
            ));
        }

        let panel_conf_path = Path::new("/etc/nginx/sites-available/panel.conf");
        let prev_conf = fs::read(panel_conf_path).ok();
        let acme_root = Path::new("/var/www/acme");
        fs::create_dir_all(acme_root).map_err(|e| format!("gagal membuat /var/www/acme: {e}"))?;

        let reload_nginx = || -> Result<(), String> {
            let t = Command::new("nginx")
                .arg("-t")
                .output()
                .map_err(|e| format!("nginx -t gagal dijalankan: {e}"))?;
            if !t.status.success() {
                return Err(format!(
                    "nginx -t gagal: {}",
                    String::from_utf8_lossy(&t.stderr).trim()
                ));
            }
            let r = Command::new("systemctl")
                .args(["reload", "nginx"])
                .output()
                .map_err(|e| format!("systemctl reload nginx gagal: {e}"))?;
            if !r.status.success() {
                return Err(format!(
                    "systemctl reload nginx gagal: {}",
                    String::from_utf8_lossy(&r.stderr).trim()
                ));
            }
            Ok(())
        };

        let rollback_panel = |prev: &Option<Vec<u8>>| {
            if let Some(old) = prev {
                let _ = atomic_write(panel_conf_path, old, Some(0o644));
                let _ = Command::new("systemctl").args(["reload", "nginx"]).output();
            }
        };

        // Step A: Tulis HTTP ACME-ready panel.conf (pertahankan block default_server 444 & ssl_reject_handshake)
        let http_conf = format!(
            "server {{\n    listen 80 default_server;\n    listen [::]:80 default_server;\n    server_name _;\n    return 444;\n}}\n\n\
server {{\n    listen 443 ssl default_server;\n    listen [::]:443 ssl default_server;\n    server_name _;\n    ssl_reject_handshake on;\n}}\n\n\
server {{\n    listen 80;\n    listen [::]:80;\n    server_name {dom};\n\n\
    location ^~ /.well-known/acme-challenge/ {{\n        root /var/www/acme;\n        default_type \"text/plain\";\n        try_files $uri =404;\n    }}\n\n\
    root /var/lib/cpanelrust/frontend;\n    index index.html;\n    location /api/ {{\n        proxy_pass http://127.0.0.1:8080;\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-Proto $scheme;\n    }}\n    location = /healthz {{ proxy_pass http://127.0.0.1:8080; }}\n    location = /readyz  {{ proxy_pass http://127.0.0.1:8080; }}\n    location / {{ try_files $uri /index.html; }}\n}}\n"
        );
        atomic_write(panel_conf_path, http_conf.as_bytes(), Some(0o644))
            .map_err(|e| format!("gagal menulis panel.conf HTTP: {e}"))?;
        if let Err(e) = reload_nginx() {
            rollback_panel(&prev_conf);
            return Err(e);
        }

        // Step B: Terbitkan sertifikat Let's Encrypt via webroot (tanpa shell interpolation)
        let cert_out = Command::new("certbot")
            .args([
                "certonly",
                "--webroot",
                "-w",
                "/var/www/acme",
                "-d",
                &dom,
                "--non-interactive",
                "--agree-tos",
                "-m",
                &mail,
                "--keep-until-expiring",
            ])
            .output()
            .map_err(|e| {
                rollback_panel(&prev_conf);
                format!("certbot gagal dijalankan: {e}")
            })?;
        if !cert_out.status.success() {
            rollback_panel(&prev_conf);
            let err_txt = String::from_utf8_lossy(&cert_out.stderr);
            let out_txt = String::from_utf8_lossy(&cert_out.stdout);
            let detail = if !err_txt.trim().is_empty() {
                err_txt.trim().to_string()
            } else {
                out_txt.trim().to_string()
            };
            return Err(format!(
                "Certbot gagal menerbitkan SSL untuk {dom}: {detail}"
            ));
        }

        // Step C: Tulis HTTPS panel.conf penuh + security headers
        let ssl_opts = if Path::new("/etc/letsencrypt/options-ssl-nginx.conf").exists() {
            "    include /etc/letsencrypt/options-ssl-nginx.conf;\n"
        } else {
            ""
        };
        let dhparam = if Path::new("/etc/letsencrypt/ssl-dhparams.pem").exists() {
            "    ssl_dhparam /etc/letsencrypt/ssl-dhparams.pem;\n"
        } else {
            ""
        };
        let https_conf = format!(
            "server {{\n    listen 80 default_server;\n    listen [::]:80 default_server;\n    server_name _;\n    return 444;\n}}\n\n\
server {{\n    listen 443 ssl default_server;\n    listen [::]:443 ssl default_server;\n    server_name _;\n    ssl_reject_handshake on;\n}}\n\n\
server {{\n    listen 80;\n    listen [::]:80;\n    server_name {dom};\n\n\
    location ^~ /.well-known/acme-challenge/ {{\n        root /var/www/acme;\n        default_type \"text/plain\";\n        try_files $uri =404;\n    }}\n\n\
    location / {{\n        return 301 https://$host$request_uri;\n    }}\n}}\n\n\
server {{\n    listen 443 ssl;\n    listen [::]:443 ssl;\n    http2 on;\n    server_name {dom};\n\n\
    ssl_certificate /etc/letsencrypt/live/{dom}/fullchain.pem;\n\
    ssl_certificate_key /etc/letsencrypt/live/{dom}/privkey.pem;\n\
{ssl_opts}{dhparam}\n\
    root /var/lib/cpanelrust/frontend;\n\
    index index.html;\n\
    client_max_body_size 1m;\n\n\
    add_header X-Content-Type-Options nosniff always;\n\
    add_header X-Frame-Options DENY always;\n\
    add_header Referrer-Policy no-referrer always;\n\
    add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n\
    add_header Content-Security-Policy \"default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'\" always;\n\
    include /etc/nginx/snippets/cpanelrust-waf-enforce*.conf;\n\n\
    location ~ /\\.(?!well-known) {{\n\
        deny all;\n\
    }}\n\n\
    location ~ ^/api/v1/databases/[^/]+/import-dump$ {{\n\
        client_max_body_size 64m;\n\
        proxy_pass http://127.0.0.1:8080;\n\
        proxy_set_header Host $host;\n\
        proxy_set_header X-Real-IP $remote_addr;\n\
        proxy_set_header X-Forwarded-Proto https;\n\
        proxy_request_buffering off;\n\
        proxy_read_timeout 240s;\n\
    }}\n\n\
    location /api/ {{\n\
        proxy_pass http://127.0.0.1:8080;\n\
        proxy_set_header Host $host;\n\
        proxy_set_header X-Real-IP $remote_addr;\n\
        proxy_set_header X-Forwarded-Proto https;\n\
        proxy_read_timeout 120s;\n\
    }}\n\
    location /baas/ {{\n\
        proxy_pass http://127.0.0.1:8080;\n\
        proxy_set_header Host $host;\n\
        proxy_set_header X-Real-IP $remote_addr;\n\
        proxy_set_header X-Forwarded-Proto https;\n\
        proxy_read_timeout 60s;\n\
    }}\n\
    location = /healthz {{ proxy_pass http://127.0.0.1:8080; }}\n\
    location = /readyz  {{ proxy_pass http://127.0.0.1:8080; }}\n\n\
    location / {{ try_files $uri /index.html; }}\n}}\n"
        );
        atomic_write(panel_conf_path, https_conf.as_bytes(), Some(0o644)).map_err(|e| {
            rollback_panel(&prev_conf);
            format!("gagal menulis panel.conf HTTPS: {e}")
        })?;
        if let Err(e) = reload_nginx() {
            rollback_panel(&prev_conf);
            return Err(e);
        }

        Ok((true, format!("SSL Let's Encrypt aktif untuk https://{dom}")))
    }

    fn rollback_file(path: &Path, prev: Option<Vec<u8>>) {
        match prev {
            Some(old) => {
                let _ = atomic_write(path, &old, Some(0o644));
            }
            None => {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_09_rollback_restores_previous_valid_config() {
        let dir = tempfile::tempdir().unwrap();
        let mgr = NginxManager::new(dir.path().to_path_buf(), true);
        let vhost = mgr.vhost_path("app.example.com");
        atomic_write(&vhost, b"server { listen 80; }", Some(0o644)).unwrap();

        // Simulasikan file korup lalu uji rollback
        let prev = fs::read(&vhost).ok();
        atomic_write(&vhost, b"server { broken", Some(0o644)).unwrap();
        let res = mgr.validate_vhost(&vhost);
        assert!(res.is_err());
        NginxManager::rollback_file(&vhost, prev);
        assert_eq!(fs::read_to_string(&vhost).unwrap(), "server { listen 80; }");

        mgr.update_vhost(
            "app.example.com",
            "server { listen 80; server_name app.example.com; }",
        )
        .unwrap();
        assert!(mgr
            .update_vhost("app.example.com", "server { broken")
            .is_err());
        assert_eq!(
            fs::read_to_string(&vhost).unwrap(),
            "server { listen 80; server_name app.example.com; }"
        );

        let log_dir = dir.path().join("logs/tenant1/app.example.com");
        fs::create_dir_all(&log_dir).unwrap();
        fs::write(log_dir.join("nginx-access.log"), "l1\nl2\nl3\n").unwrap();
        let (_, out) = mgr
            .read_site_log("tenant1", "app.example.com", "nginx_access", 2)
            .unwrap();
        assert_eq!(out, "l2\nl3");
        assert!(mgr
            .read_site_log("tenant1", "app.example.com", "../secret", 10)
            .is_err());
    }

    #[test]
    fn configure_panel_domain_validates_and_dry_runs() {
        let dir = tempfile::tempdir().unwrap();
        let mgr = NginxManager::new(dir.path().to_path_buf(), true);
        let (issued, msg) = mgr
            .configure_panel_domain("staging-cpanelrust.webmu.dev", "")
            .unwrap();
        assert!(issued);
        assert!(msg.contains("https://staging-cpanelrust.webmu.dev"));
        assert!(mgr.configure_panel_domain("bad;rm -rf /", "").is_err());
        assert!(mgr.configure_panel_domain("localhost", "").is_err());
        assert!(mgr.configure_panel_domain("a..b.com", "").is_err());
        assert!(mgr
            .configure_panel_domain("panel.example.com", "bad;email")
            .is_err());
    }

    #[test]
    fn site_os_user_is_deterministic_and_safe() {
        let u1 = NginxManager::site_os_user("qa-iso.webmu.dev");
        let u2 = NginxManager::site_os_user("QA-ISO.WEBMU.DEV");
        assert_eq!(u1, u2);
        assert!(u1.starts_with("site_"));
        assert_eq!(u1.len(), 13);
    }
}
