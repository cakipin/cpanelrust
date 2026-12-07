//! Validasi Database, File Manager (`SEC-T04`), Cron (`SEC-T06`), Firewall (`FW-T01`), & SSH Key.
use crate::error::DomainError;

pub const PROTECTED_PORTS: [u16; 4] = [22, 80, 443, 8080];

pub fn validate_db_name(s: &str) -> Result<(), DomainError> {
    let ok = (3..=32).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !s.starts_with('_');
    if ok {
        Ok(())
    } else {
        Err(DomainError::Invalid("db_name"))
    }
}

pub fn validate_rel_path(s: &str) -> Result<(), DomainError> {
    if s.starts_with('/') || s.starts_with('\\') || s.contains('\0') || s.contains('\\') {
        return Err(DomainError::Invalid("path"));
    }
    for seg in s.split('/') {
        if seg == ".." || seg == "." {
            return Err(DomainError::Invalid("path"));
        }
    }
    Ok(())
}

pub fn validate_cron_schedule(s: &str) -> Result<(), DomainError> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 5 {
        return Err(DomainError::Invalid("cron_schedule"));
    }
    for p in parts {
        if p.is_empty()
            || !p
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '*' | '/' | ',' | '-'))
        {
            return Err(DomainError::Invalid("cron_schedule"));
        }
    }
    Ok(())
}

pub fn validate_cron_command(s: &str) -> Result<(), DomainError> {
    let t = s.trim();
    if t.is_empty() || t.len() > 256 || t.contains('\n') || t.contains('\r') || t.contains('\0') {
        return Err(DomainError::Invalid("cron_command"));
    }
    if t.contains("rm -rf /") {
        return Err(DomainError::Invalid("cron_command"));
    }
    Ok(())
}

pub fn validate_ssh_pubkey(s: &str) -> Result<(), DomainError> {
    let t = s.trim();
    if t.len() < 32 || t.len() > 2048 || t.contains('\n') || t.contains('\r') {
        return Err(DomainError::Invalid("ssh_public_key"));
    }
    let mut parts = t.split_whitespace();
    let kind = parts.next().unwrap_or("");
    let key_b64 = parts.next().unwrap_or("");
    if !matches!(kind, "ssh-ed25519" | "ssh-rsa") || key_b64.len() < 20 {
        return Err(DomainError::Invalid("ssh_public_key"));
    }
    if !key_b64
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
    {
        return Err(DomainError::Invalid("ssh_public_key"));
    }
    Ok(())
}

/// Validasi aturan Firewall + **Anti-Lockout Safeguard (`FW-T01`)**.
pub fn validate_firewall_rule(
    action: &str,
    protocol: &str,
    port: i32,
    cidr: &str,
) -> Result<u16, DomainError> {
    if !matches!(action, "allow" | "deny") {
        return Err(DomainError::Invalid("action"));
    }
    if !matches!(protocol, "tcp" | "udp") {
        return Err(DomainError::Invalid("protocol"));
    }
    if !(1..=65535).contains(&port) {
        return Err(DomainError::Invalid("port"));
    }
    let p = u16::try_from(port).map_err(|_| DomainError::Invalid("port"))?;
    if action == "deny" && PROTECTED_PORTS.contains(&p) {
        return Err(DomainError::Invalid("protected_port_anti_lockout"));
    }
    let c = cidr.trim();
    if c.is_empty()
        || c.len() > 43
        || !c
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() || matches!(ch, '.' | ':' | '/'))
    {
        return Err(DomainError::Invalid("source_cidr"));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fw_t01_anti_lockout_blocks_deny_on_protected_ports() {
        for p in PROTECTED_PORTS {
            assert!(validate_firewall_rule("deny", "tcp", i32::from(p), "0.0.0.0/0").is_err());
        }
        assert!(validate_firewall_rule("deny", "tcp", 3306, "0.0.0.0/0").is_ok());
        assert!(validate_firewall_rule("allow", "tcp", 22, "10.0.0.0/8").is_ok());
    }

    #[test]
    fn sec_t04_rel_path_rejects_traversal() {
        assert!(validate_rel_path("index.php").is_ok());
        assert!(validate_rel_path("sub/app.js").is_ok());
        assert!(validate_rel_path("../etc/passwd").is_err());
        assert!(validate_rel_path("/etc/passwd").is_err());
        assert!(validate_rel_path("a\\b").is_err());
    }

    #[test]
    fn db_cron_and_ssh_validation() {
        assert!(validate_db_name("app_prod_1").is_ok());
        assert!(validate_db_name("Bad-DB").is_err());
        assert!(validate_cron_schedule("*/5 * * * *").is_ok());
        assert!(validate_cron_schedule("* * *").is_err());
        assert!(validate_ssh_pubkey(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMockKeyData1234567890 admin@host"
        )
        .is_ok());
        assert!(validate_ssh_pubkey("ssh-ed25519 bad\nnewline").is_err());
    }
}
