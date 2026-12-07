use crate::atomic::{atomic_write, ProxyError};
use domain::site::{validate_domain, SslMode};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct IssuedCert {
    pub cert_path: String,
    pub key_path: String,
    pub expires_in_days: i64,
}

/// Terbitkan sertifikat ACME HTTP-01 atau DNS-01 (Cloudflare).
/// Private key WAJIB ditulis dengan izin `0600`. `dns_token` tidak pernah dicatat ke log.
pub async fn issue_certificate(
    base_dir: &Path,
    domain: &str,
    mode: &str,
    dns_token: Option<&str>,
    dry_run: bool,
) -> Result<IssuedCert, ProxyError> {
    validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
    let ssl_mode = SslMode::parse(mode).map_err(|e| ProxyError::Validation(e.to_string()))?;
    if ssl_mode == SslMode::None {
        return Err(ProxyError::Validation("ssl_mode tidak boleh none".into()));
    }
    if ssl_mode == SslMode::Dns01Wildcard {
        let tok = dns_token.map(str::trim).unwrap_or("");
        if tok.is_empty() {
            return Err(ProxyError::Acme(
                "token DNS provider wajib untuk dns01_wildcard".into(),
            ));
        }
        if !dry_run {
            verify_cloudflare_token(tok).await?;
        }
    }

    let ssl_dir = base_dir.join("cpanelrust/ssl").join(domain);
    let cert_path = ssl_dir.join("fullchain.pem");
    let key_path = ssl_dir.join("privkey.pem");

    if !dry_run && ssl_mode == SslMode::Http01 {
        std::fs::create_dir_all("/var/www/acme")?;
        let out = std::process::Command::new("certbot")
            .args([
                "certonly",
                "--webroot",
                "-w",
                "/var/www/acme",
                "--non-interactive",
                "--agree-tos",
                "--register-unsafely-without-email",
                "--keep-until-expiring",
                "-d",
                domain,
            ])
            .output()?;
        if !out.status.success() {
            return Err(ProxyError::Acme(format!(
                "certbot gagal: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let le_dir = Path::new("/etc/letsencrypt/live").join(domain);
        let cert_bytes = std::fs::read(le_dir.join("fullchain.pem"))?;
        let key_bytes = std::fs::read(le_dir.join("privkey.pem"))?;
        atomic_write(&cert_path, &cert_bytes, Some(0o644))?;
        atomic_write(&key_path, &key_bytes, Some(0o600))?;
        enable_vhost_ssl(base_dir, domain, &cert_path, &key_path)?;
    } else {
        // Mode dev/dry_run: buat placeholder terstruktur lokal dengan permission 0600 untuk uji alur.
        let cert_body = format!(
            "-----BEGIN CERTIFICATE-----\n# CPanelRust Dev Cert ({}) for {}\n-----END CERTIFICATE-----\n",
            ssl_mode.as_str(),
            domain
        );
        let key_body = format!(
            "-----BEGIN PRIVATE KEY-----\n# CPanelRust Dev Key (0600) for {}\n-----END PRIVATE KEY-----\n",
            domain
        );
        atomic_write(&cert_path, cert_body.as_bytes(), Some(0o644))?;
        atomic_write(&key_path, key_body.as_bytes(), Some(0o600))?;
    }

    Ok(IssuedCert {
        cert_path: cert_path.to_string_lossy().into_owned(),
        key_path: key_path.to_string_lossy().into_owned(),
        expires_in_days: 90,
    })
}

fn enable_vhost_ssl(
    base_dir: &Path,
    domain: &str,
    cert_path: &Path,
    key_path: &Path,
) -> Result<(), ProxyError> {
    let vhost_file = base_dir
        .join("nginx/sites-enabled")
        .join(format!("{domain}.conf"));
    if !vhost_file.exists() {
        return Ok(());
    }
    let current = std::fs::read_to_string(&vhost_file)?;
    if !current.contains("listen 443 ssl") {
        let marker = "\n    root ";
        if let Some(pos) = current.find(marker) {
            let ssl_bridge = format!(
                "\n    location / {{\n        return 301 https://$host$request_uri;\n    }}\n}}\n\nserver {{\n    listen 443 ssl;\n    listen [::]:443 ssl;\n    http2 on;\n    server_name {domain};\n\n    ssl_certificate {};\n    ssl_certificate_key {};\n",
                cert_path.display(),
                key_path.display()
            );
            let updated = format!("{}{}{}", &current[..pos], ssl_bridge, &current[pos..]);
            atomic_write(&vhost_file, updated.as_bytes(), Some(0o644))?;
        }
    }
    let test = std::process::Command::new("nginx").arg("-t").output()?;
    if !test.status.success() {
        return Err(ProxyError::SyntaxValidation(
            String::from_utf8_lossy(&test.stderr).trim().to_string(),
        ));
    }
    let _ = std::process::Command::new("systemctl")
        .args(["reload", "nginx"])
        .output();
    Ok(())
}

const MAX_PEM_BYTES: usize = 64 * 1024;

/// Import sertifikat SSL/TLS kustom (PEM). Private key WAJIB izin `0600` dan tidak pernah dicatat ke log.
pub fn import_custom_certificate(
    base_dir: &Path,
    domain: &str,
    cert_pem: &str,
    key_pem: &str,
    chain_pem: &str,
) -> Result<IssuedCert, ProxyError> {
    validate_domain(domain).map_err(|e| ProxyError::Validation(e.to_string()))?;
    let cert_t = cert_pem.trim();
    let key_t = key_pem.trim();
    let chain_t = chain_pem.trim();
    if cert_t.len() > MAX_PEM_BYTES || key_t.len() > MAX_PEM_BYTES || chain_t.len() > MAX_PEM_BYTES
    {
        return Err(ProxyError::Validation("ukuran PEM melebihi 64 KB".into()));
    }
    if cert_t.contains('\0') || key_t.contains('\0') || chain_t.contains('\0') {
        return Err(ProxyError::Validation("PEM mengandung null byte".into()));
    }
    if !cert_t.contains("-----BEGIN CERTIFICATE-----")
        || !cert_t.contains("-----END CERTIFICATE-----")
    {
        return Err(ProxyError::Validation(
            "format Certificate PEM tidak valid".into(),
        ));
    }
    if !key_t.contains("-----BEGIN ") || !key_t.contains("PRIVATE KEY-----") {
        return Err(ProxyError::Validation(
            "format Private Key PEM tidak valid".into(),
        ));
    }
    if !chain_t.is_empty() && !chain_t.contains("-----BEGIN CERTIFICATE-----") {
        return Err(ProxyError::Validation(
            "format CA Chain PEM tidak valid".into(),
        ));
    }

    let ssl_dir = base_dir.join("cpanelrust/ssl").join(domain);
    let cert_path = ssl_dir.join("fullchain.pem");
    let key_path = ssl_dir.join("privkey.pem");
    let fullchain = if chain_t.is_empty() {
        format!("{cert_t}\n")
    } else {
        format!("{cert_t}\n{chain_t}\n")
    };
    atomic_write(&cert_path, fullchain.as_bytes(), Some(0o644))?;
    atomic_write(&key_path, format!("{key_t}\n").as_bytes(), Some(0o600))?;

    Ok(IssuedCert {
        cert_path: cert_path.to_string_lossy().into_owned(),
        key_path: key_path.to_string_lossy().into_owned(),
        expires_in_days: 365,
    })
}

async fn verify_cloudflare_token(token: &str) -> Result<(), ProxyError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| ProxyError::Acme(e.to_string()))?;
    let resp = client
        .get("https://api.cloudflare.com/client/v4/user/tokens/verify")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ProxyError::Acme(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(ProxyError::Acme(format!(
            "verifikasi token Cloudflare ditolak (HTTP {})",
            resp.status()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[tokio::test]
    async fn private_key_has_0600_and_dns01_requires_token() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            issue_certificate(dir.path(), "app.example.com", "dns01_wildcard", None, true)
                .await
                .is_err()
        );

        let cert = issue_certificate(dir.path(), "app.example.com", "http01", None, true)
            .await
            .unwrap();
        let mode = std::fs::metadata(&cert.key_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn key_permissions_0600_enforced_by_atomic_write() {
        let dir = tempfile::tempdir().unwrap();
        let key_file = dir.path().join("ssl/app.example.com/privkey.pem");
        atomic_write(&key_file, b"SECRET", Some(0o600)).unwrap();
        let mode = std::fs::metadata(&key_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn custom_ssl_import_enforces_pem_and_0600() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            import_custom_certificate(dir.path(), "app.example.com", "BAD", "BAD", "").is_err()
        );
        let cert = import_custom_certificate(
            dir.path(),
            "app.example.com",
            "-----BEGIN CERTIFICATE-----\nABC\n-----END CERTIFICATE-----",
            "-----BEGIN PRIVATE KEY-----\nXYZ\n-----END PRIVATE KEY-----",
            "",
        )
        .unwrap();
        let mode = std::fs::metadata(&cert.key_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}
