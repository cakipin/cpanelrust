//! Validasi ketat domain, tenant, runtime, PHP, dan SSL (`SEC-T04`, `SEC-T06`).
use crate::error::DomainError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhpSettings {
    #[serde(default = "def_mem")]
    pub memory_limit: String,
    #[serde(default = "def_time")]
    pub max_execution_time: u32,
    #[serde(default = "def_time")]
    pub max_input_time: u32,
    #[serde(default = "def_vars")]
    pub max_input_vars: u32,
    #[serde(default = "def_upload")]
    pub post_max_size: String,
    #[serde(default = "def_upload")]
    pub upload_max_filesize: String,
    #[serde(default)]
    pub extra_directives: String,
}

fn def_mem() -> String {
    "512M".into()
}
fn def_time() -> u32 {
    60
}
fn def_vars() -> u32 {
    10000
}
fn def_upload() -> String {
    "64M".into()
}

impl Default for PhpSettings {
    fn default() -> Self {
        Self {
            memory_limit: def_mem(),
            max_execution_time: def_time(),
            max_input_time: def_time(),
            max_input_vars: def_vars(),
            post_max_size: def_upload(),
            upload_max_filesize: def_upload(),
            extra_directives: String::new(),
        }
    }
}

impl PhpSettings {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !matches!(
            self.memory_limit.as_str(),
            "128M" | "256M" | "512M" | "1024M" | "2048M"
        ) {
            return Err(DomainError::Invalid("memory_limit"));
        }
        if !(30..=600).contains(&self.max_execution_time)
            || !(30..=600).contains(&self.max_input_time)
        {
            return Err(DomainError::Invalid("php_timeout"));
        }
        if !(1000..=50000).contains(&self.max_input_vars) {
            return Err(DomainError::Invalid("max_input_vars"));
        }
        for (val, label) in [
            (&self.post_max_size, "post_max_size"),
            (&self.upload_max_filesize, "upload_max_filesize"),
        ] {
            if !matches!(
                val.as_str(),
                "16M" | "32M" | "64M" | "128M" | "256M" | "512M"
            ) {
                return Err(DomainError::Invalid(label));
            }
        }
        let _ = self.parse_directives()?;
        Ok(())
    }

    pub fn parse_directives(&self) -> Result<Vec<(String, String)>, DomainError> {
        let mut out = Vec::new();
        for raw in self.extra_directives.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            let clean = line.strip_suffix(';').unwrap_or(line).trim();
            let Some((k, v)) = clean.split_once('=') else {
                return Err(DomainError::Invalid("extra_directives"));
            };
            let (k, v) = (k.trim(), v.trim());
            let ok_k = !k.is_empty()
                && k.len() <= 64
                && k.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
            let ok_v = !v.is_empty()
                && v.len() <= 128
                && v.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | ':' | '-'));
            if !ok_k || !ok_v {
                return Err(DomainError::Invalid("extra_directives"));
            }
            out.push((k.to_string(), v.to_string()));
        }
        Ok(out)
    }

    pub fn to_ini_pairs(&self) -> Result<Vec<(String, String)>, DomainError> {
        self.validate()?;
        let mut pairs = vec![
            ("memory_limit".into(), self.memory_limit.clone()),
            (
                "max_execution_time".into(),
                self.max_execution_time.to_string(),
            ),
            ("max_input_time".into(), self.max_input_time.to_string()),
            ("max_input_vars".into(), self.max_input_vars.to_string()),
            ("post_max_size".into(), self.post_max_size.clone()),
            (
                "upload_max_filesize".into(),
                self.upload_max_filesize.clone(),
            ),
        ];
        pairs.extend(self.parse_directives()?);
        Ok(pairs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeType {
    Static,
    Php,
    WordPress,
    NodeJs,
    Rust,
    Python,
    Proxy,
}

impl RuntimeType {
    pub fn as_str(self) -> &'static str {
        match self {
            RuntimeType::Static => "static",
            RuntimeType::Php => "php",
            RuntimeType::WordPress => "wordpress",
            RuntimeType::NodeJs => "nodejs",
            RuntimeType::Rust => "rust",
            RuntimeType::Python => "python",
            RuntimeType::Proxy => "proxy",
        }
    }

    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "static" => Ok(RuntimeType::Static),
            "php" => Ok(RuntimeType::Php),
            "wordpress" => Ok(RuntimeType::WordPress),
            "nodejs" => Ok(RuntimeType::NodeJs),
            "rust" => Ok(RuntimeType::Rust),
            "python" => Ok(RuntimeType::Python),
            "proxy" => Ok(RuntimeType::Proxy),
            _ => Err(DomainError::Invalid("runtime_type")),
        }
    }

    pub fn is_php_like(self) -> bool {
        matches!(self, RuntimeType::Php | RuntimeType::WordPress)
    }

    pub fn uses_app_port(self) -> bool {
        matches!(
            self,
            RuntimeType::NodeJs | RuntimeType::Rust | RuntimeType::Python | RuntimeType::Proxy
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SslMode {
    None,
    Http01,
    Dns01Wildcard,
    Custom,
}

impl SslMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SslMode::None => "none",
            SslMode::Http01 => "http01",
            SslMode::Dns01Wildcard => "dns01_wildcard",
            SslMode::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "none" => Ok(SslMode::None),
            "http01" => Ok(SslMode::Http01),
            "dns01_wildcard" => Ok(SslMode::Dns01Wildcard),
            "custom" => Ok(SslMode::Custom),
            _ => Err(DomainError::Invalid("ssl_mode")),
        }
    }
}

pub fn validate_tenant_name(s: &str) -> Result<(), DomainError> {
    let ok_len = (3..=32).contains(&s.len());
    let ok_chars = s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if ok_len && ok_chars && !s.starts_with('-') && !s.ends_with('-') {
        Ok(())
    } else {
        Err(DomainError::Invalid("tenant_name"))
    }
}

pub fn validate_domain(s: &str) -> Result<(), DomainError> {
    if !(3..=253).contains(&s.len()) || s.contains("..") {
        return Err(DomainError::Invalid("domain"));
    }
    let labels: Vec<&str> = s.split('.').collect();
    if labels.len() < 2 {
        return Err(DomainError::Invalid("domain"));
    }
    for label in &labels {
        if !(1..=63).contains(&label.len()) || label.starts_with('-') || label.ends_with('-') {
            return Err(DomainError::Invalid("domain"));
        }
        if !label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(DomainError::Invalid("domain"));
        }
    }
    Ok(())
}

pub fn validate_php_version(s: &str) -> Result<(), DomainError> {
    if matches!(
        s,
        "5.6" | "7.4" | "8.0" | "8.1" | "8.2" | "8.3" | "8.4" | "8.5"
    ) {
        Ok(())
    } else {
        Err(DomainError::Invalid("php_version"))
    }
}

pub fn validate_proxy_port(port: i32) -> Result<u16, DomainError> {
    if (1024..=65535).contains(&port) {
        u16::try_from(port).map_err(|_| DomainError::Invalid("proxy_port"))
    } else {
        Err(DomainError::Invalid("proxy_port"))
    }
}

pub fn validate_ip_or_cidr(s: &str) -> Result<(), DomainError> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(DomainError::Invalid("ip_or_cidr"));
    }
    if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        let ip: std::net::IpAddr = ip_part
            .parse()
            .map_err(|_| DomainError::Invalid("ip_or_cidr"))?;
        let prefix: u8 = prefix_part
            .parse()
            .map_err(|_| DomainError::Invalid("ip_or_cidr"))?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        if prefix <= max {
            Ok(())
        } else {
            Err(DomainError::Invalid("ip_or_cidr"))
        }
    } else {
        trimmed
            .parse::<std::net::IpAddr>()
            .map(|_| ())
            .map_err(|_| DomainError::Invalid("ip_or_cidr"))
    }
}

pub fn validate_bot_pattern(s: &str) -> Result<(), DomainError> {
    let trimmed = s.trim();
    if !(2..=64).contains(&trimmed.len()) {
        return Err(DomainError::Invalid("bot_pattern"));
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '));
    if ok {
        Ok(())
    } else {
        Err(DomainError::Invalid("bot_pattern"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_domains_pass() {
        assert!(validate_domain("example.com").is_ok());
        assert!(validate_domain("sub-1.app.example.co.id").is_ok());
    }

    #[test]
    fn sec_t04_t06_malicious_domains_rejected() {
        for bad in [
            "a",
            "localhost",
            "../etc/passwd",
            "evil.com;rm -rf /",
            "evil.com`id`",
            "evil.com$(id)",
            "Upper.com",
            "-bad.com",
            "bad-.com",
            "bad..com",
            "bad space.com",
        ] {
            assert!(validate_domain(bad).is_err(), "seharusnya ditolak: {bad}");
        }
    }

    #[test]
    fn runtime_php_and_port_checks() {
        assert_eq!(RuntimeType::parse("php").unwrap(), RuntimeType::Php);
        assert_eq!(
            RuntimeType::parse("wordpress").unwrap(),
            RuntimeType::WordPress
        );
        assert_eq!(RuntimeType::parse("nodejs").unwrap(), RuntimeType::NodeJs);
        assert_eq!(RuntimeType::parse("rust").unwrap(), RuntimeType::Rust);
        assert_eq!(RuntimeType::parse("python").unwrap(), RuntimeType::Python);
        assert!(RuntimeType::WordPress.is_php_like());
        assert!(RuntimeType::NodeJs.uses_app_port());
        assert!(RuntimeType::Rust.uses_app_port());
        assert!(RuntimeType::parse("bash").is_err());
        assert!(validate_php_version("8.3").is_ok());
        assert!(validate_php_version("5.6").is_ok());
        assert!(validate_php_version("8.5").is_ok());
        assert!(validate_php_version("4.0").is_err());
        assert_eq!(validate_proxy_port(3000).unwrap(), 3000);
        assert!(validate_proxy_port(80).is_err());
        assert!(validate_proxy_port(70000).is_err());
    }

    #[test]
    fn php_settings_validation_and_injection_guard() {
        let s = PhpSettings {
            extra_directives: "date.timezone=UTC;\ndisplay_errors=off;".into(),
            ..Default::default()
        };
        assert!(s.to_ini_pairs().unwrap().len() >= 8);

        let bad = PhpSettings {
            extra_directives: "display_errors=off; system('id');".into(),
            ..Default::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn ssl_custom_and_security_validators() {
        assert_eq!(SslMode::parse("custom").unwrap(), SslMode::Custom);
        assert!(validate_ip_or_cidr("203.0.113.5").is_ok());
        assert!(validate_ip_or_cidr("203.0.113.0/24").is_ok());
        assert!(validate_ip_or_cidr("2001:db8::/32").is_ok());
        assert!(validate_ip_or_cidr("203.0.113.5; return 200;").is_err());
        assert!(validate_bot_pattern("AhrefsBot").is_ok());
        assert!(validate_bot_pattern("BadBot\"; return 200;").is_err());
    }
}
