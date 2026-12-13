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

/// Daftar CIDR IPv4 resmi Cloudflare Edge Proxy (`https://www.cloudflare.com/ips-v4`).
pub const CLOUDFLARE_IPV4_CIDRS: [&str; 15] = [
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
];

/// Daftar CIDR IPv6 resmi Cloudflare Edge Proxy (`https://www.cloudflare.com/ips-v6`).
pub const CLOUDFLARE_IPV6_CIDRS: [&str; 7] = [
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

fn ipv4_in_cidr(ip: std::net::Ipv4Addr, cidr: &str) -> bool {
    let Some((net_s, prefix_s)) = cidr.split_once('/') else {
        return false;
    };
    let (Ok(net), Ok(prefix)) = (net_s.parse::<std::net::Ipv4Addr>(), prefix_s.parse::<u32>())
    else {
        return false;
    };
    if prefix == 0 {
        return true;
    }
    if prefix > 32 {
        return false;
    }
    let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
    (u32::from(ip) & mask) == (u32::from(net) & mask)
}

fn ipv6_in_cidr(ip: std::net::Ipv6Addr, cidr: &str) -> bool {
    let Some((net_s, prefix_s)) = cidr.split_once('/') else {
        return false;
    };
    let (Ok(net), Ok(prefix)) = (net_s.parse::<std::net::Ipv6Addr>(), prefix_s.parse::<u32>())
    else {
        return false;
    };
    if prefix == 0 {
        return true;
    }
    if prefix > 128 {
        return false;
    }
    let mask = u128::MAX.checked_shl(128 - prefix).unwrap_or(0);
    (u128::from(ip) & mask) == (u128::from(net) & mask)
}

/// Kembalikan `true` bila `ip` merupakan alamat Edge Proxy resmi Cloudflare.
pub fn is_cloudflare_edge_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => CLOUDFLARE_IPV4_CIDRS
            .iter()
            .any(|cidr| ipv4_in_cidr(v4, cidr)),
        std::net::IpAddr::V6(v6) => CLOUDFLARE_IPV6_CIDRS
            .iter()
            .any(|cidr| ipv6_in_cidr(v6, cidr)),
    }
}

/// Pastikan IP adalah alamat publik yang aman diblokir ke IPS/UFW:
/// menolak loopback, RFC1918/ULA private, link-local, unspecified, multicast, broadcast,
/// dan seluruh CIDR Edge Proxy Cloudflare (anti-self-DoS).
pub fn is_safe_public_ban_ip(ip: std::net::IpAddr) -> bool {
    let blocked = match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
        }
        std::net::IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || is_ula || is_link_local
        }
    };
    !blocked && !is_cloudflare_edge_ip(ip)
}

/// Validasi charset token Cloudflare API (`[A-Za-z0-9_-]`, 20..=256 karakter)
/// untuk menutup celah injeksi directive config `curl -K -` melalui kutip/backslash/newline.
pub fn validate_api_token_charset(raw: &str) -> Result<&str, DomainError> {
    let t = raw.trim();
    let ok = (20..=256).contains(&t.len())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if ok {
        Ok(t)
    } else {
        Err(DomainError::Invalid("api_token"))
    }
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

    #[test]
    fn cloudflare_edge_ip_and_token_charset_guards() {
        for cf in [
            "172.70.208.52",
            "172.69.176.69",
            "104.22.224.107",
            "2606:4700::1",
        ] {
            let ip: std::net::IpAddr = cf.parse().unwrap();
            assert!(is_cloudflare_edge_ip(ip), "expected CF IP: {cf}");
            assert!(!is_safe_public_ban_ip(ip), "must not ban CF IP: {cf}");
        }
        for priv_ip in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "::1", "fc00::1"] {
            let ip: std::net::IpAddr = priv_ip.parse().unwrap();
            assert!(!is_safe_public_ban_ip(ip));
        }
        for attacker in ["92.118.39.77", "198.51.100.42"] {
            let ip: std::net::IpAddr = attacker.parse().unwrap();
            assert!(!is_cloudflare_edge_ip(ip));
            assert!(is_safe_public_ban_ip(ip));
        }
        assert!(validate_api_token_charset("cf_AbCdEf0123456789_XYZ-9876").is_ok());
        assert!(validate_api_token_charset("short_token").is_err());
        assert!(validate_api_token_charset("valid_prefix_123456\"output=/tmp/x").is_err());
        assert!(validate_api_token_charset("valid_prefix_123456\\nurl=http://127.0.0.1").is_err());
        assert!(validate_api_token_charset("valid_prefix_123456 with space").is_err());
    }
}
