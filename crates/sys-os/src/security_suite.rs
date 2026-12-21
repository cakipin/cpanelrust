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
    let (ip_part, prefix_opt) = match s.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let parsed = ip_part
        .parse::<IpAddr>()
        .map_err(|_| HostSecError::Policy("format IP/CIDR tidak valid".into()))?;
    if let Some(p_str) = prefix_opt {
        let prefix: u32 = p_str
            .parse()
            .map_err(|_| HostSecError::Policy("prefix CIDR tidak valid".into()))?;
        let valid_range = match parsed {
            IpAddr::V4(_) => (16..=32).contains(&prefix),
            IpAddr::V6(_) => (48..=128).contains(&prefix),
        };
        if !valid_range {
            return Err(HostSecError::Policy(
                "prefix CIDR terlalu lebar (IPv4 >= /16, IPv6 >= /48)".into(),
            ));
        }
    }
    if !domain::host_sec::is_safe_public_ban_ip(parsed) {
        return Err(HostSecError::Policy(
            "dilarang memblokir IP lokal/privat atau IP Edge Cloudflare".into(),
        ));
    }
    Ok(s.to_string())
}

/// Render `/etc/nginx/conf.d/00-cpanelrust-realip.conf` menggunakan CIDR resmi Cloudflare
/// agar Nginx `ngx_http_realip_module` hanya mempercayai header `CF-Connecting-IP`
/// bila koneksi TCP benar-benar datang dari Edge Cloudflare (menutup celah header spoofing).
pub fn render_cloudflare_realip_conf() -> String {
    let mut out = String::from(
        "# Managed by CPanelRust - Verified Cloudflare RealIP (Anti-Header-Spoofing)\n",
    );
    for cidr in domain::host_sec::CLOUDFLARE_IPV4_CIDRS {
        out.push_str(&format!("set_real_ip_from {cidr};\n"));
    }
    for cidr in domain::host_sec::CLOUDFLARE_IPV6_CIDRS {
        out.push_str(&format!("set_real_ip_from {cidr};\n"));
    }
    out.push_str("real_ip_header CF-Connecting-IP;\nreal_ip_recursive on;\n");
    out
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
# $remote_addr sudah terverifikasi oleh ngx_http_realip_module (00-cpanelrust-realip.conf)\n\
map $remote_addr $cpanelrust_client_ip {{\n\
    default $remote_addr;\n\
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
    let realip_conf = render_cloudflare_realip_conf();
    let http_conf = render_waf_http_conf(cfg, banned_ips);
    let snippet_conf = render_waf_enforce_snippet();

    if dry_run {
        let dir = config_base.join("security");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("00-cpanelrust-realip.conf"), &realip_conf)?;
        fs::write(dir.join("cpanelrust-waf.conf"), &http_conf)?;
        fs::write(dir.join("cpanelrust-waf-enforce.conf"), snippet_conf)?;
        return Ok(format!(
            "WAF & IPS disimulasikan (dry-run): enabled={}, banned_ips={}",
            cfg.enabled,
            banned_ips.len()
        ));
    }

    let realip_path = PathBuf::from("/etc/nginx/conf.d/00-cpanelrust-realip.conf");
    let conf_path = PathBuf::from("/etc/nginx/conf.d/cpanelrust-waf.conf");
    let snippet_dir = PathBuf::from("/etc/nginx/snippets");
    let snippet_path = snippet_dir.join("cpanelrust-waf-enforce.conf");
    fs::create_dir_all(&snippet_dir)?;

    let prev_realip = fs::read_to_string(&realip_path).ok();
    let prev_conf = fs::read_to_string(&conf_path).ok();
    let prev_snippet = fs::read_to_string(&snippet_path).ok();

    fs::write(&realip_path, &realip_conf)?;
    fs::write(&conf_path, &http_conf)?;
    fs::write(&snippet_path, snippet_conf)?;

    let test = Command::new("nginx").arg("-t").output()?;
    if !test.status.success() {
        // Fail-safe rollback!
        match prev_realip {
            Some(r) => {
                let _ = fs::write(&realip_path, r);
            }
            None => {
                let _ = fs::remove_file(&realip_path);
            }
        }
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

/// Validasi port SSH kustom: hanya izinkan 22 atau 1024..=65535 dan tolak port sistem/layanan inti.
pub fn validate_ssh_port(port: u16) -> Result<u16, String> {
    const RESERVED: [u16; 6] = [80, 443, 3306, 5432, 8080, 51820];
    if RESERVED.contains(&port) {
        return Err(format!(
            "port {port} digunakan layanan sistem dan tidak boleh dipakai untuk SSH"
        ));
    }
    if port == 22 || port >= 1024 {
        Ok(port)
    } else {
        Err("port SSH harus 22 atau antara 1024 hingga 65535".into())
    }
}

fn restore_opt_file(path: &Path, prev: &Option<Vec<u8>>) {
    match prev {
        Some(bytes) => {
            let _ = fs::write(path, bytes);
        }
        None => {
            let _ = fs::remove_file(path);
        }
    }
}

/// Konfigurasi Custom Port SSH dengan Protokol 5-Langkah Anti-Lockout
/// (mendukung Ubuntu 24.04/26.04 `ssh.socket` socket activation maupun `sshd` tradisional).
pub fn configure_ssh_port(
    config_base: &Path,
    dry_run: bool,
    new_port: u16,
    old_port: u16,
) -> Result<String, String> {
    let port = validate_ssh_port(new_port)?;
    let sshd_snippet = format!("# Managed by CPanelRust\nPort {port}\n");
    if dry_run {
        let dir = config_base.join("ssh");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("95-cpanelrust-port.conf"), &sshd_snippet).map_err(|e| e.to_string())?;
        return Ok(format!("dry-run: Port SSH diatur ke {port}/tcp."));
    }

    // 1. Buka UFW port baru TERLEBIH DAHULU (rate-limited SSH) sebelum menyentuh sshd/ssh.socket
    let new_rule = format!("{port}/tcp");
    let _ = Command::new("ufw")
        .args(["limit", &new_rule, "comment", "CPanelRust SSH"])
        .output();

    let sshd_conf_path = Path::new("/etc/ssh/sshd_config.d/95-cpanelrust-port.conf");
    let socket_dir = Path::new("/etc/systemd/system/ssh.socket.d");
    let socket_conf_path = socket_dir.join("95-cpanelrust-port.conf");

    let prev_sshd = fs::read(sshd_conf_path).ok();
    let prev_socket = fs::read(&socket_conf_path).ok();

    // 2. Tulis sshd_config.d & validasi `sshd -t`
    if let Some(parent) = sshd_conf_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("gagal membuat sshd_config.d: {e}"))?;
    }
    fs::write(sshd_conf_path, &sshd_snippet)
        .map_err(|e| format!("gagal menulis 95-cpanelrust-port.conf: {e}"))?;
    let test_out = Command::new("sshd")
        .arg("-t")
        .output()
        .map_err(|e| format!("gagal menjalankan sshd -t: {e}"))?;
    if !test_out.status.success() {
        restore_opt_file(sshd_conf_path, &prev_sshd);
        return Err(format!(
            "validasi sshd -t gagal (rollback otomatis): {}",
            String::from_utf8_lossy(&test_out.stderr).trim()
        ));
    }

    // 3. Deteksi systemd ssh.socket (Ubuntu 24.04/26.04) vs ssh.service tradisional
    let socket_active = Command::new("systemctl")
        .args(["is-active", "--quiet", "ssh.socket"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        || Command::new("systemctl")
            .args(["is-enabled", "--quiet", "ssh.socket"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

    if socket_active {
        fs::create_dir_all(socket_dir).map_err(|e| format!("gagal membuat ssh.socket.d: {e}"))?;
        let sock_body = format!(
            "# Managed by CPanelRust\n[Socket]\nListenStream=\nListenStream=0.0.0.0:{port}\nListenStream=[::]:{port}\n"
        );
        fs::write(&socket_conf_path, sock_body)
            .map_err(|e| format!("gagal menulis drop-in ssh.socket: {e}"))?;
        let _ = Command::new("systemctl").arg("daemon-reload").output();
        let _ = Command::new("systemctl")
            .args(["restart", "ssh.socket", "ssh.service"])
            .output();
    } else {
        let reload = Command::new("systemctl").args(["reload", "ssh"]).output();
        if reload.map(|o| !o.status.success()).unwrap_or(true) {
            let _ = Command::new("systemctl").args(["restart", "ssh"]).output();
        }
    }

    // 4. Verifikasi nyata port baru benar-benar LISTEN via `ss -tlnH`
    let filter = format!("sport = :{port}");
    let mut listening = false;
    for _ in 0..4 {
        if let Ok(out) = Command::new("ss").args(["-tlnH", &filter]).output() {
            if !String::from_utf8_lossy(&out.stdout).trim().is_empty() {
                listening = true;
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    if !listening {
        // ROLLBACK OTOMATIS agar admin tidak pernah terkunci!
        restore_opt_file(sshd_conf_path, &prev_sshd);
        restore_opt_file(&socket_conf_path, &prev_socket);
        let _ = Command::new("systemctl").arg("daemon-reload").output();
        if socket_active {
            let _ = Command::new("systemctl")
                .args(["restart", "ssh.socket", "ssh.service"])
                .output();
        } else {
            let _ = Command::new("systemctl").args(["restart", "ssh"]).output();
        }
        return Err(format!(
            "port SSH {port} tidak terdeteksi LISTEN setelah restart — konfigurasi di-rollback otomatis ke port sebelumnya"
        ));
    }

    // 5. Tutup rule UFW port lama HANYA jika port baru sudah terbukti LISTEN
    if old_port > 0 && old_port != port {
        let old_rule = format!("{old_port}/tcp");
        let _ = Command::new("ufw")
            .args(["--force", "delete", "limit", &old_rule])
            .output();
        let _ = Command::new("ufw")
            .args(["--force", "delete", "allow", &old_rule])
            .output();
    }

    Ok(format!(
        "Port SSH berhasil diubah ke {port}/tcp (terverifikasi LISTEN + UFW limit aktif)."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_waf_conf_with_verified_remote_addr_and_realip() {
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
        assert!(out.contains("map $remote_addr $cpanelrust_client_ip"));
        assert!(!out.contains("$http_cf_connecting_ip"));
        assert!(out.contains("203.0.113.9 1;"));
        assert!(out.contains("information_schema"));
        assert!(out.contains("sqlmap"));
        assert!(out.contains("rate=15r/m"));

        let realip = render_cloudflare_realip_conf();
        assert!(realip.contains("set_real_ip_from 172.64.0.0/13;"));
        assert!(realip.contains("real_ip_header CF-Connecting-IP;"));
        assert!(realip.contains("real_ip_recursive on;"));
    }

    #[test]
    fn rejects_localhost_cloudflare_and_malformed_ban_ip() {
        assert!(validate_ban_ip("127.0.0.1").is_err());
        assert!(validate_ban_ip("::1").is_err());
        assert!(validate_ban_ip("172.70.208.52").is_err());
        assert!(validate_ban_ip("104.22.224.107").is_err());
        assert!(validate_ban_ip("198.51.100.0/8").is_err());
        assert!(validate_ban_ip("1.2.3.4; return 200").is_err());
        assert!(validate_ban_ip("92.118.39.77").is_ok());
        assert!(validate_ban_ip("198.51.100.42").is_ok());
        assert!(validate_ban_ip("198.51.100.0/24").is_ok());
    }

    #[test]
    fn validate_ssh_port_and_dry_run_configure() {
        assert_eq!(validate_ssh_port(22).unwrap(), 22);
        assert_eq!(validate_ssh_port(2222).unwrap(), 2222);
        assert!(validate_ssh_port(0).is_err());
        assert!(validate_ssh_port(21).is_err());
        assert!(validate_ssh_port(80).is_err());
        assert!(validate_ssh_port(443).is_err());
        assert!(validate_ssh_port(3306).is_err());
        assert!(validate_ssh_port(5432).is_err());
        assert!(validate_ssh_port(8080).is_err());
        assert!(validate_ssh_port(51820).is_err());

        let dir = std::env::temp_dir().join(format!("cpanelrust-sshport-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let msg = configure_ssh_port(&dir, true, 2222, 22).unwrap();
        assert!(msg.contains("2222"));
        let body = fs::read_to_string(dir.join("ssh/95-cpanelrust-port.conf")).unwrap();
        assert!(body.contains("Port 2222"));
        let _ = fs::remove_dir_all(&dir);
    }
}
