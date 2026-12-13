//! Bounded, zero-secret Host Security Signal Scanner (`agentd`) untuk AI Security Audit.
//! Didesain khusus untuk VPS 1 vCPU / 956 MiB RAM: baca tail log terbatas, skip node_modules/.git,
//! tidak pernah membaca atau mengirim isi file konfigurasi/secret.

use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    net::IpAddr,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspiciousIp {
    pub ip: String,
    pub hits_403: u32,
    pub hits_404: u32,
    pub hits_5xx: u32,
    pub sample_uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshAttacker {
    pub ip: String,
    pub failed_attempts: u32,
}

#[derive(Debug, Clone, Default)]
pub struct HostSecuritySignals {
    pub ufw_active: bool,
    pub ssh_failed_24h: u32,
    pub top_suspicious_ips: Vec<SuspiciousIp>,
    pub suspicious_files: Vec<String>,
    pub world_writable_paths: Vec<String>,
    pub open_listening_ports: Vec<String>,
    pub ssh_password_auth_enabled: bool,
    pub top_ssh_attackers: Vec<SshAttacker>,
}

/// Sanitasi path URI dari log Nginx: potong query string (`?...`) agar token/secret tidak bocor,
/// dan hanya izinkan karakter ASCII aman maks 72 karakter (anti-prompt-injection).
pub fn sanitize_uri_path(raw: &str) -> String {
    let without_query = raw.split('?').next().unwrap_or("/");
    without_query
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'))
        .take(72)
        .collect()
}

/// Parse 1 baris Nginx combined access log: `<ip> - - [...] "<METHOD> <URI> HTTP/..." <STATUS> ...`
pub fn parse_nginx_suspicious_hit(line: &str) -> Option<(String, u16, String)> {
    let ip_str = line.split_whitespace().next()?.trim();
    let ip: IpAddr = ip_str.parse().ok()?;
    if !domain::host_sec::is_safe_public_ban_ip(ip) {
        return None;
    }
    let first_quote = line.find('"')?;
    let after_first = &line[first_quote + 1..];
    let second_quote = after_first.find('"')?;
    let req_part = &after_first[..second_quote];
    let mut req_tokens = req_part.split_whitespace();
    let _method = req_tokens.next()?;
    let raw_uri = req_tokens.next().unwrap_or("/");
    let after_req = after_first[second_quote + 1..].trim_start();
    let status_str = after_req.split_whitespace().next()?;
    let status: u16 = status_str.parse().ok()?;
    if status == 403 || status == 404 || (500..600).contains(&status) {
        Some((ip.to_string(), status, sanitize_uri_path(raw_uri)))
    } else {
        None
    }
}

fn read_tail_string(path: &Path, max_bytes: u64) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > max_bytes {
        let _ = f.seek(SeekFrom::End(-(max_bytes as i64)));
    }
    let mut buf = Vec::with_capacity(max_bytes.min(len) as usize);
    f.take(max_bytes).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn collect_nginx_suspicious_ips() -> Vec<SuspiciousIp> {
    let mut log_files = Vec::new();
    let main_log = Path::new("/var/log/nginx/access.log");
    if main_log.is_file() {
        log_files.push(main_log.to_path_buf());
    }
    let site_logs_root = Path::new("/var/lib/cpanelrust/agent/logs");
    if let Ok(tenants) = fs::read_dir(site_logs_root) {
        for tenant_entry in tenants.flatten().take(20) {
            let t_path = tenant_entry.path();
            let direct = t_path.join("access.log");
            if direct.is_file() {
                log_files.push(direct);
            }
            if t_path.is_dir() {
                if let Ok(domains) = fs::read_dir(&t_path) {
                    for dom_entry in domains.flatten().take(20) {
                        let d_path = dom_entry.path();
                        for fname in ["nginx-access.log", "access.log"] {
                            let cand = d_path.join(fname);
                            if cand.is_file() {
                                log_files.push(cand);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let mut agg: HashMap<String, (u32, u32, u32, String)> = HashMap::new();
    for lf in log_files.into_iter().take(20) {
        let Some(tail) = read_tail_string(&lf, 192 * 1024) else {
            continue;
        };
        for line in tail.lines().rev().take(1500) {
            let Some((ip, status, uri)) = parse_nginx_suspicious_hit(line) else {
                continue;
            };
            let entry = agg.entry(ip).or_insert_with(|| (0, 0, 0, uri.clone()));
            if status == 403 {
                entry.0 = entry.0.saturating_add(1);
                entry.3 = uri;
            } else if status == 404 {
                entry.1 = entry.1.saturating_add(1);
            } else if status >= 500 {
                entry.2 = entry.2.saturating_add(1);
            }
        }
    }

    let mut list: Vec<SuspiciousIp> = agg
        .into_iter()
        .filter_map(|(ip, (h403, h404, h5xx, sample_uri))| {
            if h403 + h404 + h5xx >= 3 {
                Some(SuspiciousIp {
                    ip,
                    hits_403: h403,
                    hits_404: h404,
                    hits_5xx: h5xx,
                    sample_uri,
                })
            } else {
                None
            }
        })
        .collect();
    list.sort_by(|a, b| {
        let sa = a.hits_403 * 3 + a.hits_5xx * 2 + a.hits_404;
        let sb = b.hits_403 * 3 + b.hits_5xx * 2 + b.hits_404;
        sb.cmp(&sa)
    });
    list.truncate(10);
    list
}

pub fn has_webshell_signature(content: &str) -> Option<&'static str> {
    let lower = content.to_ascii_lowercase();
    for (pat, label) in [
        ("eval(base64_decode", "eval+base64_decode"),
        ("gzinflate(base64_decode", "gzinflate+base64_decode"),
        ("shell_exec($_", "shell_exec_superglobal"),
        ("passthru($_", "passthru_superglobal"),
        ("system($_get", "system_get"),
        ("system($_post", "system_post"),
    ] {
        if lower.contains(pat) {
            return Some(label);
        }
    }
    None
}

fn scan_web_tree_bounded(
    root: &Path,
    suspicious_files: &mut Vec<String>,
    world_writable: &mut Vec<String>,
) {
    if !root.is_dir() {
        return;
    }
    let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut visited = 0usize;

    while let Some((dir, depth)) = stack.pop() {
        if depth > 5 || visited >= 1500 {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            visited += 1;
            if visited >= 1500 {
                break;
            }
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if matches!(
                name_str.as_ref(),
                "node_modules" | ".git" | ".next" | "vendor" | "cache"
            ) {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'))
                .take(96)
                .collect::<String>();

            if let Ok(meta) = entry.metadata() {
                let mode = meta.permissions().mode() & 0o777;
                if (mode & 0o002) != 0 && world_writable.len() < 15 {
                    world_writable.push(format!("{rel} (0{mode:o})"));
                }
            }

            if ft.is_dir() {
                stack.push((path, depth + 1));
            } else if ft.is_file() && suspicious_files.len() < 15 {
                let lower_name = name_str.to_ascii_lowercase();
                let is_php = lower_name.ends_with(".php") || lower_name.ends_with(".phtml");
                if is_php {
                    if rel.contains("/uploads/") {
                        suspicious_files.push(format!("{rel} [php_in_uploads]"));
                    } else if let Some(sig) = inspect_php_file(&path) {
                        suspicious_files.push(format!("{rel} [{sig}]"));
                    }
                }
            }
        }
    }
}

fn inspect_php_file(path: &Path) -> Option<&'static str> {
    let f = File::open(path).ok()?;
    let mut sample = Vec::with_capacity(16_384);
    f.take(16_384).read_to_end(&mut sample).ok()?;
    let s = String::from_utf8_lossy(&sample);
    has_webshell_signature(&s)
}

fn check_ufw_active() -> bool {
    Command::new("ufw")
        .arg("status")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("Status: active"))
        .unwrap_or(false)
}

/// Ekstrak IP publik penyerang dari 1 baris log auth SSH (`journalctl -u ssh`).
pub fn parse_ssh_failure_ip(line: &str) -> Option<String> {
    if !(line.contains("Failed password")
        || line.contains("Invalid user")
        || line.contains("Connection closed by authenticating user")
        || line.contains("Disconnected from invalid user"))
    {
        return None;
    }
    let idx = line.find(" from ")?;
    let rest = &line[idx + 6..];
    let raw_tok = rest
        .split_whitespace()
        .next()?
        .trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '[' | ']'));
    let ip: IpAddr = raw_tok.parse().ok()?;
    if domain::host_sec::is_safe_public_ban_ip(ip) {
        Some(ip.to_string())
    } else {
        None
    }
}

fn collect_ssh_failures_24h() -> (u32, Vec<SshAttacker>) {
    let Ok(out) = Command::new("journalctl")
        .args([
            "-u",
            "ssh",
            "-u",
            "sshd",
            "--since",
            "-24h",
            "--no-pager",
            "-n",
            "1500",
        ])
        .output()
    else {
        return (0, Vec::new());
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut total = 0u32;
    let mut per_ip: HashMap<String, u32> = HashMap::new();
    for line in text.lines() {
        if line.contains("Failed password")
            || line.contains("Invalid user")
            || line.contains("Connection closed by authenticating user")
            || line.contains("Disconnected from invalid user")
        {
            total = total.saturating_add(1);
            if let Some(ip) = parse_ssh_failure_ip(line) {
                let entry = per_ip.entry(ip).or_insert(0);
                *entry = entry.saturating_add(1);
            }
        }
    }
    let mut attackers: Vec<SshAttacker> = per_ip
        .into_iter()
        .filter_map(|(ip, failed_attempts)| {
            if failed_attempts >= 5 {
                Some(SshAttacker {
                    ip,
                    failed_attempts,
                })
            } else {
                None
            }
        })
        .collect();
    attackers.sort_by_key(|a| std::cmp::Reverse(a.failed_attempts));
    attackers.truncate(8);
    (total, attackers)
}

fn check_ssh_password_auth() -> bool {
    let mut enabled = false;
    let mut files = vec![Path::new("/etc/ssh/sshd_config").to_path_buf()];
    if let Ok(rd) = fs::read_dir("/etc/ssh/sshd_config.d") {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) == Some("conf") {
                files.push(e.path());
            }
        }
    }
    for f in files {
        if let Ok(txt) = fs::read_to_string(&f) {
            for line in txt.lines() {
                let t = line.trim();
                if t.starts_with('#') || t.is_empty() {
                    continue;
                }
                let mut parts = t.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if k.eq_ignore_ascii_case("PasswordAuthentication") {
                        enabled = v.eq_ignore_ascii_case("yes");
                    }
                }
            }
        }
    }
    enabled
}

fn collect_external_listening_ports() -> Vec<String> {
    let Ok(out) = Command::new("ss").args(["-tulnH"]).output() else {
        return Vec::new();
    };
    let mut set = BTreeSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let proto = cols[0];
        let local = cols[4];
        if local.starts_with("127.") || local.starts_with("[::1]") {
            continue;
        }
        let clean: String = format!("{proto}:{local}")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '[' | ']' | '*' | '-'))
            .take(48)
            .collect();
        set.insert(clean);
        if set.len() >= 20 {
            break;
        }
    }
    set.into_iter().collect()
}

pub fn collect_signals(dry_run: bool) -> HostSecuritySignals {
    if dry_run {
        return HostSecuritySignals {
            ufw_active: true,
            ssh_failed_24h: 0,
            top_suspicious_ips: Vec::new(),
            suspicious_files: Vec::new(),
            world_writable_paths: Vec::new(),
            open_listening_ports: vec!["tcp:0.0.0.0:22".into(), "tcp:0.0.0.0:443".into()],
            ssh_password_auth_enabled: false,
            top_ssh_attackers: Vec::new(),
        };
    }

    let mut suspicious_files = Vec::new();
    let mut world_writable_paths = Vec::new();
    scan_web_tree_bounded(
        Path::new("/var/www"),
        &mut suspicious_files,
        &mut world_writable_paths,
    );
    let (ssh_failed_24h, top_ssh_attackers) = collect_ssh_failures_24h();

    HostSecuritySignals {
        ufw_active: check_ufw_active(),
        ssh_failed_24h,
        top_suspicious_ips: collect_nginx_suspicious_ips(),
        suspicious_files,
        world_writable_paths,
        open_listening_ports: collect_external_listening_ports(),
        ssh_password_auth_enabled: check_ssh_password_auth(),
        top_ssh_attackers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nginx_hit_and_redacts_query_and_injection() {
        let line = r#"185.220.101.9 - - [12/Dec/2026:10:15:02 +0700] "GET /wp-login.php?token=SECRET123&x=<script> HTTP/2.0" 403 162 "-" "sqlmap""#;
        let (ip, code, uri) = parse_nginx_suspicious_hit(line).expect("parsed");
        assert_eq!(ip, "185.220.101.9");
        assert_eq!(code, 403);
        assert_eq!(uri, "/wp-login.php");

        let loopback = r#"127.0.0.1 - - [12/Dec/2026:10:15:02 +0700] "GET /healthz HTTP/1.1" 404 12 "-" "curl""#;
        assert!(parse_nginx_suspicious_hit(loopback).is_none());

        let cf_edge = r#"172.70.208.52 - - [13/Dec/2026:07:37:11 +0700] "POST /api/v1/security/ai-audit/runs HTTP/2.0" 500 26 "-" "Chrome""#;
        assert!(parse_nginx_suspicious_hit(cf_edge).is_none());
    }

    #[test]
    fn parses_ssh_brute_force_attacker_ip_safely() {
        let line = "Dec 13 01:12:04 cpanelrust sshd[1234]: Invalid user admin from 92.118.39.77 port 54120";
        assert_eq!(parse_ssh_failure_ip(line).as_deref(), Some("92.118.39.77"));
        let priv_line = "Dec 13 01:12:04 cpanelrust sshd[1234]: Failed password for root from 127.0.0.1 port 54120";
        assert!(parse_ssh_failure_ip(priv_line).is_none());
    }

    #[test]
    fn detects_webshell_signatures_cleanly() {
        assert_eq!(
            has_webshell_signature("<?php eval(base64_decode($_POST['cmd'])); ?>"),
            Some("eval+base64_decode")
        );
        assert_eq!(has_webshell_signature("<?php echo 'hello world'; ?>"), None);
    }
}
