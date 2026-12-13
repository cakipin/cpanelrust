//! Renderer template MiniJinja deterministik (tanpa side-effect sistem).
use minijinja::Environment;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TemplateError {
    #[error("template render gagal: {0}")]
    Render(#[from] minijinja::Error),
}

#[derive(Debug, Clone, Serialize)]
pub struct VhostSpec {
    pub domain: String,
    pub doc_root: String,
    pub runtime_type: String,
    pub php_socket: Option<String>,
    pub proxy_port: Option<u16>,
    pub ssl_enabled: bool,
    pub ssl_cert_path: Option<String>,
    pub ssl_key_path: Option<String>,
    pub access_log_path: Option<String>,
    pub error_log_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhpPoolSpec {
    pub pool_name: String,
    pub user: String,
    pub group: String,
    pub socket_path: String,
    pub open_basedir: String,
    pub max_children: u32,
    #[serde(default)]
    pub php_ini_values: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TenantSliceSpec {
    pub slice_name: String,
    pub cpu_quota_percent: u32,
    pub memory_max_mb: u32,
    pub tasks_max: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppServiceSpec {
    pub domain: String,
    pub runtime_type: String,
    pub user: String,
    pub working_dir: String,
    pub port: u16,
    pub exec_start: String,
}

const VHOST_TPL: &str = r#"# Managed by CPanelRust - {{ domain }}
server {
    listen 80;
    listen [::]:80;
    server_name {{ domain }};

    location ^~ /.well-known/acme-challenge/ {
        root /var/www/acme;
        default_type "text/plain";
        try_files $uri =404;
    }
{% if ssl_enabled and ssl_cert_path and ssl_key_path %}
    location / {
        return 301 https://$host$request_uri;
    }
}

server {
    listen 443 ssl;
    listen [::]:443 ssl;
    http2 on;
    server_name {{ domain }};

    ssl_certificate {{ ssl_cert_path }};
    ssl_certificate_key {{ ssl_key_path }};
{% endif %}
{% if access_log_path %}    access_log {{ access_log_path }};
{% endif %}{% if error_log_path %}    error_log {{ error_log_path }} warn;
{% endif %}    root {{ doc_root }};
    index index.php index.html;

    add_header X-Frame-Options "SAMEORIGIN" always;
    add_header X-Content-Type-Options "nosniff" always;
    include /etc/nginx/snippets/cpanelrust-waf-enforce*.conf;

    location ~ /\.(?!well-known) {
        deny all;
    }

{% if (runtime_type == "php" or runtime_type == "wordpress") and php_socket %}
    client_max_body_size 64m;
    location ~* /(?:wp-content/uploads|uploads)/.*\.php$ {
        deny all;
    }
{% if runtime_type == "wordpress" %}
    location = /xmlrpc.php {
        deny all;
    }
    location ~* /(?:wp-config\.php|\.htaccess) {
        deny all;
    }
{% endif %}
    location / {
        try_files $uri $uri/ /index.php?$query_string;
    }
    location ~ \.php$ {
        include fastcgi_params;
        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;
        fastcgi_pass unix:{{ php_socket }};
    }
{% elif (runtime_type == "proxy" or runtime_type == "nodejs" or runtime_type == "rust" or runtime_type == "python") and proxy_port %}
    location = /logo.png {
        proxy_pass http://127.0.0.1:{{ proxy_port }};
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_intercept_errors on;
        error_page 502 503 504 = @cpanelrust_logo;
    }
    location @cpanelrust_logo {
        try_files /logo.png =404;
    }
    location / {
        proxy_pass http://127.0.0.1:{{ proxy_port }};
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_intercept_errors on;
        error_page 502 503 504 = @cpanelrust_welcome;
    }
    location @cpanelrust_welcome {
        try_files /index.html =502;
    }
{% else %}
    location / {
        try_files $uri $uri/ =404;
    }
{% endif %}
}
"#;

const PHP_POOL_TPL: &str = r#"; Managed by CPanelRust
[{{ pool_name }}]
user = {{ user }}
group = {{ group }}
listen = {{ socket_path }}
listen.owner = www-data
listen.group = www-data
listen.mode = 0660
pm = dynamic
pm.max_children = {{ max_children }}
pm.start_servers = 2
pm.min_spare_servers = 1
pm.max_spare_servers = 4
php_admin_value[open_basedir] = {{ open_basedir }}:/tmp
{% for pair in php_ini_values %}
php_admin_value[{{ pair[0] }}] = {{ pair[1] }}
{% endfor %}
"#;

const SLICE_TPL: &str = r#"# Managed by CPanelRust
[Unit]
Description=CPanelRust Tenant Slice {{ slice_name }}

[Slice]
CPUQuota={{ cpu_quota_percent }}%
MemoryMax={{ memory_max_mb }}M
TasksMax={{ tasks_max }}
"#;

pub fn render_nginx_vhost(spec: &VhostSpec) -> Result<String, TemplateError> {
    let mut env = Environment::new();
    env.add_template("vhost", VHOST_TPL)?;
    Ok(env.get_template("vhost")?.render(spec)?)
}

pub fn render_php_fpm_pool(spec: &PhpPoolSpec) -> Result<String, TemplateError> {
    let mut env = Environment::new();
    env.add_template("pool", PHP_POOL_TPL)?;
    Ok(env.get_template("pool")?.render(spec)?)
}

const APP_SERVICE_TPL: &str = r#"# Managed by CPanelRust ({{ runtime_type }})
[Unit]
Description=CPanelRust {{ runtime_type }} App - {{ domain }}
After=network.target

[Service]
Type=simple
User={{ user }}
Group={{ user }}
WorkingDirectory={{ working_dir }}
Environment=PORT={{ port }}
Environment=HOST=127.0.0.1
ExecStart={{ exec_start }}
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
"#;

pub fn render_tenant_slice(spec: &TenantSliceSpec) -> Result<String, TemplateError> {
    let mut env = Environment::new();
    env.add_template("slice", SLICE_TPL)?;
    Ok(env.get_template("slice")?.render(spec)?)
}

pub fn render_app_service_unit(spec: &AppServiceSpec) -> Result<String, TemplateError> {
    let mut env = Environment::new();
    env.add_template("app_service", APP_SERVICE_TPL)?;
    Ok(env.get_template("app_service")?.render(spec)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_php_vhost_and_pool_and_slice() {
        let vhost = render_nginx_vhost(&VhostSpec {
            domain: "app.example.com".into(),
            doc_root: "/var/www/t1/app.example.com/public".into(),
            runtime_type: "php".into(),
            php_socket: Some("/run/php/php8.3-app.example.com.sock".into()),
            proxy_port: None,
            ssl_enabled: false,
            ssl_cert_path: None,
            ssl_key_path: None,
            access_log_path: Some(
                "/var/lib/cpanelrust/agent/logs/t1/app.example.com/nginx-access.log".into(),
            ),
            error_log_path: Some(
                "/var/lib/cpanelrust/agent/logs/t1/app.example.com/nginx-error.log".into(),
            ),
        })
        .unwrap();
        assert!(vhost.contains("server_name app.example.com;"));
        assert!(vhost.contains(
            "access_log /var/lib/cpanelrust/agent/logs/t1/app.example.com/nginx-access.log;"
        ));
        assert!(vhost.contains(
            "error_log /var/lib/cpanelrust/agent/logs/t1/app.example.com/nginx-error.log warn;"
        ));
        assert!(vhost.contains("fastcgi_pass unix:/run/php/php8.3-app.example.com.sock;"));

        let pool = render_php_fpm_pool(&PhpPoolSpec {
            pool_name: "app_example_com".into(),
            user: "t1".into(),
            group: "t1".into(),
            socket_path: "/run/php/php8.3-app.example.com.sock".into(),
            open_basedir: "/var/www/t1/app.example.com".into(),
            max_children: 10,
            php_ini_values: vec![("memory_limit".into(), "512M".into())],
        })
        .unwrap();
        assert!(pool.contains("php_admin_value[open_basedir]"));

        let slice = render_tenant_slice(&TenantSliceSpec {
            slice_name: "tenant-t1".into(),
            cpu_quota_percent: 100,
            memory_max_mb: 1024,
            tasks_max: 128,
        })
        .unwrap();
        assert!(slice.contains("MemoryMax=1024M"));

        let wp_vhost = render_nginx_vhost(&VhostSpec {
            domain: "blog.example.com".into(),
            doc_root: "/var/www/t1/blog.example.com/public".into(),
            runtime_type: "wordpress".into(),
            php_socket: Some("/run/php/php8.3-blog.example.com.sock".into()),
            proxy_port: None,
            ssl_enabled: false,
            ssl_cert_path: None,
            ssl_key_path: None,
            access_log_path: None,
            error_log_path: None,
        })
        .unwrap();
        assert!(wp_vhost.contains("location = /xmlrpc.php"));
        assert!(wp_vhost.contains("location ~ /\\.(?!well-known)"));
        assert!(wp_vhost.contains("wp-content/uploads|uploads"));

        let node_unit = render_app_service_unit(&AppServiceSpec {
            domain: "api.example.com".into(),
            runtime_type: "nodejs".into(),
            user: "t1".into(),
            working_dir: "/var/www/t1/api.example.com/public".into(),
            port: 3000,
            exec_start: "/usr/bin/node server.js".into(),
        })
        .unwrap();
        assert!(node_unit.contains("Environment=PORT=3000"));
    }

    #[test]
    fn renders_proxy_and_rust_vhost_with_welcome_fallback_and_no_source_leak() {
        for rt in ["rust", "proxy"] {
            let vhost = render_nginx_vhost(&VhostSpec {
                domain: format!("{rt}.example.com"),
                doc_root: format!("/var/www/t1/{rt}.example.com/public"),
                runtime_type: rt.into(),
                php_socket: None,
                proxy_port: Some(8081),
                ssl_enabled: false,
                ssl_cert_path: None,
                ssl_key_path: None,
                access_log_path: None,
                error_log_path: None,
            })
            .unwrap();
            assert!(vhost.contains("proxy_pass http://127.0.0.1:8081;"));
            assert!(vhost.contains("proxy_intercept_errors on;"));
            assert!(vhost.contains("error_page 502 503 504 = @cpanelrust_welcome;"));
            assert!(vhost.contains("location @cpanelrust_welcome"));
            assert!(vhost.contains("try_files /index.html =502;"));
            assert!(vhost.contains("location = /logo.png"));
            assert!(vhost.contains("location @cpanelrust_logo"));
            assert!(vhost.contains("try_files /logo.png =404;"));
            assert!(vhost.contains("location ~ /\\.(?!well-known)"));
            assert!(!vhost.contains("try_files $uri /index.html"));
        }
    }
}
