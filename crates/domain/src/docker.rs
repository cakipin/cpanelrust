//! Validasi Docker, Compose Policy (`SEC-T05` / `AC-01` / `AC-02`), & Anti-Bypass Port (`SEC-T09` / `AC-11`).
use crate::error::DomainError;

pub const DANGEROUS_CAPS: [&str; 6] = [
    "SYS_ADMIN",
    "NET_ADMIN",
    "SYS_PTRACE",
    "SYS_MODULE",
    "DAC_READ_SEARCH",
    "ALL",
];

pub const SENSITIVE_HOST_PREFIXES: [&str; 13] = [
    "/", "/etc", "/proc", "/sys", "/dev", "/root", "/boot", "/var/run", "/run", "/usr", "/bin",
    "/sbin", "/lib",
];

pub fn validate_project_name(s: &str) -> Result<(), DomainError> {
    let ok = (3..=32).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && !s.starts_with('-')
        && !s.ends_with('-');
    if ok {
        Ok(())
    } else {
        Err(DomainError::Invalid("project_name"))
    }
}

pub fn validate_container_action(s: &str) -> Result<(), DomainError> {
    if matches!(s, "start" | "stop" | "restart" | "remove") {
        Ok(())
    } else {
        Err(DomainError::Invalid("container_action"))
    }
}

pub fn validate_image_name(s: &str) -> Result<(), DomainError> {
    let t = s.trim();
    if t.is_empty()
        || t.len() > 256
        || !t
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | ':' | '@'))
    {
        return Err(DomainError::Invalid("image"));
    }
    Ok(())
}

/// Anti-Bypass Firewall Guard (`SEC-T09` / `AC-11`):
/// Wajib bind `127.0.0.1:<host_port>:<container_port>[/tcp|/udp]` (`host_port` 1024..=65535).
pub fn validate_port_mapping(spec: &str) -> Result<(u16, u16, &'static str), DomainError> {
    let raw = spec.trim();
    let (main, proto) = match raw.split_once('/') {
        Some((m, "tcp")) => (m, "tcp"),
        Some((m, "udp")) => (m, "udp"),
        Some(_) => return Err(DomainError::Invalid("port_protocol")),
        None => (raw, "tcp"),
    };
    let parts: Vec<&str> = main.split(':').collect();
    if parts.len() != 3 || parts[0] != "127.0.0.1" {
        return Err(DomainError::Invalid("port_must_bind_loopback"));
    }
    let host_port: u16 = parts[1]
        .parse()
        .map_err(|_| DomainError::Invalid("host_port"))?;
    let cont_port: u16 = parts[2]
        .parse()
        .map_err(|_| DomainError::Invalid("container_port"))?;
    if host_port < 1024 || cont_port == 0 {
        return Err(DomainError::Invalid("port_range"));
    }
    Ok((host_port, cont_port, proto))
}

/// Default-deny bind mount host sensitif & `/var/run/docker.sock` (`SEC-T05` / `AC-01` / `AC-02`).
pub fn validate_volume_mount(tenant: &str, spec: &str) -> Result<(), DomainError> {
    let t = spec.trim();
    if t.is_empty() || t.contains("..") || t.contains("docker.sock") {
        return Err(DomainError::Invalid("forbidden_volume_mount"));
    }
    let src = t.split(':').next().unwrap_or("");
    if src.starts_with('/') {
        let allowed_prefix = format!("/var/www/{tenant}/");
        if !src.starts_with(&allowed_prefix) {
            return Err(DomainError::Invalid("host_path_mount_denied"));
        }
        for p in SENSITIVE_HOST_PREFIXES {
            if src == p {
                return Err(DomainError::Invalid("host_path_mount_denied"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_t09_anti_bypass_rejects_public_and_unspecified_ports() {
        assert_eq!(
            validate_port_mapping("127.0.0.1:3000:80").unwrap(),
            (3000, 80, "tcp")
        );
        assert!(validate_port_mapping("8080:80").is_err());
        assert!(validate_port_mapping("0.0.0.0:8080:80").is_err());
        assert!(validate_port_mapping(":::8080:80").is_err());
        assert!(validate_port_mapping("127.0.0.1:80:80").is_err());
    }

    #[test]
    fn sec_t05_blocks_docker_sock_and_host_roots() {
        assert!(
            validate_volume_mount("acme", "/var/run/docker.sock:/var/run/docker.sock").is_err()
        );
        assert!(validate_volume_mount("acme", "/:/host").is_err());
        assert!(validate_volume_mount("acme", "/etc:/etc:ro").is_err());
        assert!(validate_volume_mount("acme", "/var/www/other/app:/app").is_err());
        assert!(validate_volume_mount("acme", "app_data:/data").is_ok());
        assert!(validate_volume_mount("acme", "/var/www/acme/app:/var/www/html").is_ok());
    }
}
