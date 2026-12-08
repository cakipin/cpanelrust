//! Native Nginx WAF + IPS Auto-Ban + WireGuard VPN Server (`wg0`) engine.
use crate::firewall::HostSecError;
use std::{
    fs,
    io::Write,
    net::IpAddr,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Debug, Clone)]
pub struct WafConfigSpec {
    pub enabled: bool,
    pub block_sqli: bool,
    pub block_xss: bool,
    pub block_lfi: bool,
    pub block_scanners: bool,
    pub rate_limit_login: bool,
    pub rate_limit_rpm: u32,
}

#[derive(Debug, Clone)]
pub struct VpnPeerSpec {
    pub name: String,
    pub public_key: String,
    pub allowed_ip: String,
}

#[derive(Debug, Clone)]
pub struct VpnStatusInfo {
    pub installed: bool,
    pub active: bool,
    pub interface_name: String,
    pub listen_port: u32,
    pub subnet: String,
    pub server_public_key: String,
    pub active_peers: u32,
    pub detail: String,
}

pub fn validate_ban_ip(raw: &str) -> Result<String, HostSecError> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 64 || s.contains(char::is_whitespace) || s.contains(';') {
        return Err(HostSecError::Policy("IP tidak valid".into()));
    }
    let ip_part = s.split('/').next().unwrap_or(s);
    ip_part
        .parse::<IpAddr>()
        .map_err(|_| HostSecError::Policy("format IP/CIDR tidak valid".into()))?;
    if ip_part == "127.0.0.1" || ip_part == "::1" {
        return Err(HostSecError::Policy("dilarang memblokir localhost".into()));
    }
    Ok(s.to_string())
}

pub fn render_waf_http_conf(cfg: &WafConfigSpec, banned_ips: &[String]) -> String {
    let mut banned_lines = String::new();
    for ip in banned_ips {
        let base_ip = ip.split('/').next().unwrap_or(ip).trim();
        if base_ip.parse::<IpAddr>().is_ok() {
            banned_lines.push_str(&format!("    {base_ip} 1;\n"));
        }
    }

    let mut uri_rules = String::new();
    if cfg.enabled {
        if cfg.block_sqli {
            uri_rules.push_str(
                "    \"~*(union(\\+|%20|\\s)+select|information_schema|sleep\\(|benchmark\\(|load_file\\(|into(\\+|%20|\\s)+outfile)\" 1;\n",
            );
        }
        if cfg.block_xss {
            uri_rules.push_str("    \"~*(<script|%3cscript|javascript:|onerror=|onload=)\" 1;\n");
        }
        if cfg.block_lfi {
            uri_rules.push_str(
                "    \"~*(\\.\\./|\\.\\.%2f|/etc/passwd|/etc/shadow|wp-config\\.php\\.bak)\" 1;\n",
            );
        }
    }

    let mut ua_rules = String::new();
    if cfg.enabled && cfg.block_scanners {
        ua_rules.push_str(
            "    \"~*(sqlmap|nikto|wpscan|acunetix|masscan|nmap|dirbuster|gobuster|nuclei)\" 1;\n",
        );
    }

    let rpm = cfg.rate_limit_rpm.clamp(5, 600);
    let rate_zone = if cfg.enabled && cfg.rate_limit_login {
        format!("limit_req_zone $cpanelrust_client_ip zone=cpanelrust_login:10m rate={rpm}r/m;\n")
    } else {
        "# rate_limit_login disabled\n".to_string()
    };

    format!(
        "# Managed by CPanelRust WAF & IPS\n\
map $http_cf_connecting_ip $cpanelrust_client_ip {{\n\
    default $http_cf_connecting_ip;\n\
    \"\"      $remote_addr;\n\
}}\n\n\
map $cpanelrust_client_ip $cpanelrust_ip_banned {{\n\
    default 0;\n\
{banned_lines}}}\n\n\
map $request_uri $cpanelrust_waf_uri_hit {{\n\
    default 0;\n\
{uri_rules}}}\n\n\
map $http_user_agent $cpanelrust_waf_ua_hit {{\n\
    default 0;\n\
{ua_rules}}}\n\n\
{rate_zone}"
    )
}

pub fn render_waf_enforce_snippet() -> &'static str {
    "# Managed by CPanelRust WAF Enforce\n\
if ($cpanelrust_ip_banned = 1) {\n\
    return 403;\n\
}\n\
if ($cpanelrust_waf_uri_hit = 1) {\n\
    return 403;\n\
}\n\
if ($cpanelrust_waf_ua_hit = 1) {\n\
    return 403;\n\
}\n"
}

pub fn sync_waf_and_ips(
    config_base: &Path,
    dry_run: bool,
    cfg: &WafConfigSpec,
    banned_ips: &[String],
) -> Result<String, HostSecError> {
    for ip in banned_ips {
        validate_ban_ip(ip)?;
    }
    let http_conf = render_waf_http_conf(cfg, banned_ips);
    let snippet_conf = render_waf_enforce_snippet();

    if dry_run {
        let dir = config_base.join("security");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("cpanelrust-waf.conf"), &http_conf)?;
        fs::write(dir.join("cpanelrust-waf-enforce.conf"), snippet_conf)?;
        return Ok(format!(
            "WAF & IPS disimulasikan (dry-run): enabled={}, banned_ips={}",
            cfg.enabled,
            banned_ips.len()
        ));
    }

    let conf_path = PathBuf::from("/etc/nginx/conf.d/cpanelrust-waf.conf");
    let snippet_dir = PathBuf::from("/etc/nginx/snippets");
    let snippet_path = snippet_dir.join("cpanelrust-waf-enforce.conf");
    fs::create_dir_all(&snippet_dir)?;

    let prev_conf = fs::read_to_string(&conf_path).ok();
    let prev_snippet = fs::read_to_string(&snippet_path).ok();

    fs::write(&conf_path, &http_conf)?;
    fs::write(&snippet_path, snippet_conf)?;

    let test = Command::new("nginx").arg("-t").output()?;
    if !test.status.success() {
        // Fail-safe rollback!
        match prev_conf {
            Some(c) => {
                let _ = fs::write(&conf_path, c);
            }
            None => {
                let _ = fs::remove_file(&conf_path);
            }
        }
        match prev_snippet {
            Some(s) => {
                let _ = fs::write(&snippet_path, s);
            }
            None => {
                let _ = fs::remove_file(&snippet_path);
            }
        }
        let stderr = String::from_utf8_lossy(&test.stderr);
        return Err(HostSecError::Policy(format!(
            "nginx -t gagal (rollback): {stderr}"
        )));
    }
    let _ = Command::new("systemctl").args(["reload", "nginx"]).status();

    // Sync banned IPs ke UFW (idempoten)
    for ip in banned_ips {
        let _ = Command::new("ufw")
            .args([
                "insert",
                "1",
                "deny",
                "from",
                ip,
                "to",
                "any",
                "comment",
                "cpanelrust-ips",
            ])
            .output();
    }

    Ok(format!(
        "WAF & IPS tersinkron ke Nginx & UFW (enabled={}, banned_ips={})",
        cfg.enabled,
        banned_ips.len()
    ))
}

fn ensure_wg_server_keys(wg_dir: &Path) -> Result<(String, String), HostSecError> {
    fs::create_dir_all(wg_dir)?;
    let _ = fs::set_permissions(wg_dir, fs::Permissions::from_mode(0o700));
    let priv_path = wg_dir.join("server.key");
    let pub_path = wg_dir.join("server.pub");
    if priv_path.is_file() && pub_path.is_file() {
        return Ok((
            fs::read_to_string(&priv_path)?.trim().to_string(),
            fs::read_to_string(&pub_path)?.trim().to_string(),
        ));
    }
    let (priv_key, pub_key) = vpn_generate_keypair(false)?;
    fs::write(&priv_path, format!("{priv_key}\n"))?;
    let _ = fs::set_permissions(&priv_path, fs::Permissions::from_mode(0o600));
    fs::write(&pub_path, format!("{pub_key}\n"))?;
    let _ = fs::set_permissions(&pub_path, fs::Permissions::from_mode(0o644));
    Ok((priv_key, pub_key))
}

pub fn vpn_generate_keypair(dry_run: bool) -> Result<(String, String), HostSecError> {
    if dry_run {
        return Ok((
            "DRYRUN_PRIVATE_KEY_BASE64_0000000000000000=".into(),
            "DRYRUN_PUBLIC_KEY_BASE64_00000000000000000=".into(),
        ));
    }
    let priv_out = Command::new("wg").arg("genkey").output()?;
    if !priv_out.status.success() {
        return Err(HostSecError::Policy(
            "wg genkey gagal (wireguard-tools belum terpasang?)".into(),
        ));
    }
    let priv_key = String::from_utf8_lossy(&priv_out.stdout).trim().to_string();
    let mut child = Command::new("wg")
        .arg("pubkey")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(priv_key.as_bytes());
    }
    let pub_out = child.wait_with_output()?;
    if !pub_out.status.success() {
        return Err(HostSecError::Policy("wg pubkey gagal".into()));
    }
    let pub_key = String::from_utf8_lossy(&pub_out.stdout).trim().to_string();
    Ok((priv_key, pub_key))
}

pub fn vpn_status(dry_run: bool) -> VpnStatusInfo {
    if dry_run {
        return VpnStatusInfo {
            installed: true,
            active: false,
            interface_name: "wg0".into(),
            listen_port: 51820,
            subnet: "10.88.0.0/24".into(),
            server_public_key: "DRYRUN_SERVER_PUBKEY=".into(),
            active_peers: 0,
            detail: "dry-run".into(),
        };
    }
    let installed = Command::new("which")
        .arg("wg")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let server_pub = fs::read_to_string("/etc/wireguard/server.pub")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if !installed {
        return VpnStatusInfo {
            installed: false,
            active: false,
            interface_name: "wg0".into(),
            listen_port: 51820,
            subnet: "10.88.0.0/24".into(),
            server_public_key: server_pub,
            active_peers: 0,
            detail: "wireguard-tools belum terpasang di host".into(),
        };
    }
    let show = Command::new("wg").args(["show", "wg0"]).output();
    match show {
        Ok(o) if o.status.success() => {
            let stdout = String::from_utf8_lossy(&o.stdout);
            let peers = stdout.lines().filter(|l| l.starts_with("peer:")).count() as u32;
            VpnStatusInfo {
                installed: true,
                active: true,
                interface_name: "wg0".into(),
                listen_port: 51820,
                subnet: "10.88.0.0/24".into(),
                server_public_key: server_pub,
                active_peers: peers,
                detail: "WireGuard wg0 aktif".into(),
            }
        }
        _ => VpnStatusInfo {
            installed: true,
            active: false,
            interface_name: "wg0".into(),
            listen_port: 51820,
            subnet: "10.88.0.0/24".into(),
            server_public_key: server_pub,
            active_peers: 0,
            detail: "WireGuard terpasang (nonaktif)".into(),
        },
    }
}

pub fn vpn_apply(
    dry_run: bool,
    enable: bool,
    peers: &[VpnPeerSpec],
) -> Result<VpnStatusInfo, HostSecError> {
    if dry_run {
        let mut st = vpn_status(true);
        st.active = enable;
        st.active_peers = peers.len() as u32;
        st.detail = if enable {
            "dry-run active"
        } else {
            "dry-run stopped"
        }
        .into();
        return Ok(st);
    }

    let wg_dir = PathBuf::from("/etc/wireguard");
    if !enable {
        let _ = Command::new("wg-quick").args(["down", "wg0"]).output();
        let _ = Command::new("systemctl")
            .args(["disable", "wg-quick@wg0"])
            .output();
        return Ok(vpn_status(false));
    }

    let (priv_key, _pub_key) = ensure_wg_server_keys(&wg_dir)?;
    let mut conf = format!(
        "[Interface]\n\
Address = 10.88.0.1/24\n\
ListenPort = 51820\n\
PrivateKey = {priv_key}\n\
SaveConfig = false\n"
    );
    for p in peers {
        conf.push_str(&format!(
            "\n# Peer: {}\n[Peer]\nPublicKey = {}\nAllowedIPs = {}\n",
            p.name, p.public_key, p.allowed_ip
        ));
    }
    let conf_path = wg_dir.join("wg0.conf");
    fs::write(&conf_path, conf)?;
    let _ = fs::set_permissions(&conf_path, fs::Permissions::from_mode(0o600));

    // Buka port UDP 51820 di UFW
    let _ = Command::new("ufw")
        .args(["allow", "51820/udp", "comment", "cpanelrust-wireguard"])
        .output();

    // Restart interface wg0 dengan konfigurasi terbaru
    let _ = Command::new("wg-quick").args(["down", "wg0"]).output();
    let up = Command::new("wg-quick").args(["up", "wg0"]).output()?;
    if !up.status.success() {
        let err = String::from_utf8_lossy(&up.stderr);
        return Err(HostSecError::Policy(format!(
            "wg-quick up wg0 gagal: {err}"
        )));
    }
    let _ = Command::new("systemctl")
        .args(["enable", "wg-quick@wg0"])
        .output();
    Ok(vpn_status(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_waf_conf_with_cloudflare_ip_and_rules() {
        let cfg = WafConfigSpec {
            enabled: true,
            block_sqli: true,
            block_xss: true,
            block_lfi: true,
            block_scanners: true,
            rate_limit_login: true,
            rate_limit_rpm: 15,
        };
        let out = render_waf_http_conf(&cfg, &["203.0.113.9".into()]);
        assert!(out.contains("$http_cf_connecting_ip"));
        assert!(out.contains("203.0.113.9 1;"));
        assert!(out.contains("information_schema"));
        assert!(out.contains("sqlmap"));
        assert!(out.contains("rate=15r/m"));
    }

    #[test]
    fn rejects_localhost_and_malformed_ban_ip() {
        assert!(validate_ban_ip("127.0.0.1").is_err());
        assert!(validate_ban_ip("::1").is_err());
        assert!(validate_ban_ip("1.2.3.4; return 200").is_err());
        assert!(validate_ban_ip("198.51.100.42").is_ok());
    }
}
