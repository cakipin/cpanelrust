//! Manajemen Firewall (`UFW` + `nftables` snapshot) & SSH Keys dengan Anti-Lockout Safeguard (`FW-T01`).
use domain::host_sec::{validate_firewall_rule, validate_ssh_pubkey, PROTECTED_PORTS};
use std::{
    collections::BTreeSet,
    env, fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
};
use thiserror::Error;

const SSH_KEYS_BEGIN: &str = "# BEGIN CPANELRUST_SSH_KEYS";
const SSH_KEYS_END: &str = "# END CPANELRUST_SSH_KEYS";

#[derive(Debug, Error)]
pub enum HostSecError {
    #[error("kebijakan keamanan menolak: {0}")]
    Policy(String),
    #[error("I/O gagal: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct FwRuleSpec {
    pub action: String,
    pub protocol: String,
    pub port: i32,
    pub source_cidr: String,
}

fn rule_key(action: &str, protocol: &str, port: u16, cidr: &str) -> String {
    format!("{action}|{protocol}|{port}|{}", cidr.trim())
}

fn apply_ufw_rule(delete: bool, action: &str, protocol: &str, port: u16, cidr: &str) {
    // Anti-Lockout mutlak: port terproteksi tidak pernah dihapus atau di-deny
    if PROTECTED_PORTS.contains(&port) && (delete || action != "allow") {
        return;
    }
    let ufw_action = if action == "allow" { "allow" } else { "deny" };
    let port_str = port.to_string();
    let cidr_clean = if cidr.trim() == "0.0.0.0/0" {
        "any"
    } else {
        cidr.trim()
    };
    let mut cmd = Command::new("ufw");
    if delete {
        cmd.args([
            "--force", "delete", ufw_action, "proto", protocol, "from", cidr_clean, "to", "any",
            "port", &port_str,
        ]);
    } else {
        cmd.args([
            ufw_action,
            "proto",
            protocol,
            "from",
            cidr_clean,
            "to",
            "any",
            "port",
            &port_str,
            "comment",
            "cpanelrust",
        ]);
    }
    let _ = cmd.output();
}

pub fn sync_firewall_rules(
    base_dir: &Path,
    rules: &[FwRuleSpec],
    dry_run: bool,
) -> Result<(), HostSecError> {
    let mut lines = vec![
        "# Managed by CPanelRust (Anti-Lockout Safeguard aktif)".to_string(),
        "table inet cpanelrust {".to_string(),
        "  chain input {".to_string(),
        "    type filter hook input priority 0; policy drop;".to_string(),
        "    ct state established,related accept".to_string(),
        "    iif lo accept".to_string(),
    ];
    for p in PROTECTED_PORTS {
        lines.push(format!("    tcp dport {p} accept # protected"));
    }

    let mut desired_custom: Vec<(String, String, u16, String)> = Vec::new();
    for r in rules {
        let port = validate_firewall_rule(&r.action, &r.protocol, r.port, &r.source_cidr)
            .map_err(|e| HostSecError::Policy(e.to_string()))?;
        let verdict = if r.action == "allow" {
            "accept"
        } else {
            "drop"
        };
        lines.push(format!(
            "    ip saddr {} {} dport {} {}",
            r.source_cidr.trim(),
            r.protocol,
            port,
            verdict
        ));
        if !PROTECTED_PORTS.contains(&port) {
            desired_custom.push((
                r.action.clone(),
                r.protocol.clone(),
                port,
                r.source_cidr.trim().to_string(),
            ));
        }
    }
    lines.push("  }".to_string());
    lines.push("}".to_string());

    let dir = base_dir.join("cpanelrust");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("firewall.nft"), lines.join("\n") + "\n")?;

    if !dry_run {
        let managed_path = dir.join("ufw_managed.txt");
        let prev_lines: BTreeSet<String> = fs::read_to_string(&managed_path)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        let next_set: BTreeSet<String> = desired_custom
            .iter()
            .map(|(a, p, port, c)| rule_key(a, p, *port, c))
            .collect();

        // Hapus rule custom lama yang sudah dicabut user (tidak pernah menyentuh port 22/80/443)
        for old in prev_lines.difference(&next_set) {
            let parts: Vec<&str> = old.split('|').collect();
            if parts.len() == 4 {
                if let Ok(port) = parts[2].parse::<u16>() {
                    apply_ufw_rule(true, parts[0], parts[1], port, parts[3]);
                }
            }
        }

        // Terapkan seluruh rule custom aktif ke UFW
        for (a, p, port, c) in &desired_custom {
            apply_ufw_rule(false, a, p, *port, c);
        }

        let body = next_set.into_iter().collect::<Vec<_>>().join("\n");
        fs::write(
            &managed_path,
            if body.is_empty() {
                String::new()
            } else {
                format!("{body}\n")
            },
        )?;
    }

    Ok(())
}

pub fn reset_safe_firewall(base_dir: &Path) -> Result<(), HostSecError> {
    sync_firewall_rules(base_dir, &[], false)
}

fn upsert_ssh_keys_block(existing: &str, keys: &[String]) -> String {
    let mut outside = Vec::new();
    let mut skipping = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed == SSH_KEYS_BEGIN {
            skipping = true;
            continue;
        }
        if skipping {
            if trimmed == SSH_KEYS_END {
                skipping = false;
            }
            continue;
        }
        outside.push(line);
    }

    let mut out = outside.join("\n").trim_end().to_string();
    let clean_keys: Vec<&str> = keys
        .iter()
        .map(|k| k.trim())
        .filter(|k| !k.is_empty())
        .collect();
    if !clean_keys.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(SSH_KEYS_BEGIN);
        out.push('\n');
        for k in clean_keys {
            out.push_str(k);
            out.push('\n');
        }
        out.push_str(SSH_KEYS_END);
        out.push('\n');
    } else if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn resolve_admin_authorized_keys() -> Option<PathBuf> {
    if let Ok(user) = env::var("PANEL_SSH_USER") {
        let u = user.trim();
        if !u.is_empty()
            && u.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        {
            return Some(PathBuf::from(format!("/home/{u}/.ssh/authorized_keys")));
        }
    }
    if let Ok(entries) = fs::read_dir("/home") {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join(".ssh/authorized_keys"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        if let Some(first) = candidates.into_iter().next() {
            return Some(first);
        }
    }
    None
}

pub fn sync_ssh_keys(base_dir: &Path, keys: &[String], dry_run: bool) -> Result<(), HostSecError> {
    for k in keys {
        validate_ssh_pubkey(k).map_err(|e| HostSecError::Policy(e.to_string()))?;
    }
    let dir = base_dir.join("cpanelrust");
    fs::create_dir_all(&dir)?;
    let path = dir.join("authorized_keys");
    let body = keys.iter().map(|k| k.trim()).collect::<Vec<_>>().join("\n") + "\n";
    fs::write(&path, body.as_bytes())?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

    if !dry_run {
        if let Some(target) = resolve_admin_authorized_keys() {
            let meta = fs::metadata(&target).ok();
            let existing = fs::read_to_string(&target).unwrap_or_default();
            let updated = upsert_ssh_keys_block(&existing, keys);
            fs::write(&target, updated.as_bytes())?;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
            if let Some(m) = meta {
                let owner = format!("{}:{}", m.uid(), m.gid());
                let target_str = target.to_string_lossy();
                let _ = Command::new("chown")
                    .args([owner.as_str(), target_str.as_ref()])
                    .output();
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_keys_managed_block_preserves_existing_admin_keys() {
        let orig = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPrimaryAdminKey cakipin79@mac\n";
        let added = upsert_ssh_keys_block(
            orig,
            &["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAISecondaryKey dev@laptop".into()],
        );
        assert!(added.contains("PrimaryAdminKey"));
        assert!(added.contains(SSH_KEYS_BEGIN));
        assert!(added.contains("SecondaryKey"));
        assert!(added.contains(SSH_KEYS_END));

        let cleared = upsert_ssh_keys_block(&added, &[]);
        assert!(cleared.contains("PrimaryAdminKey"));
        assert!(!cleared.contains("SecondaryKey"));
        assert!(!cleared.contains(SSH_KEYS_BEGIN));
    }

    #[test]
    fn dry_run_sync_firewall_validates_and_writes_nft() {
        let tmp = tempfile::tempdir().unwrap();
        let rules = vec![FwRuleSpec {
            action: "allow".into(),
            protocol: "tcp".into(),
            port: 3306,
            source_cidr: "0.0.0.0/0".into(),
        }];
        sync_firewall_rules(tmp.path(), &rules, true).unwrap();
        let nft = fs::read_to_string(tmp.path().join("cpanelrust/firewall.nft")).unwrap();
        assert!(nft.contains("tcp dport 3306 accept"));
        assert!(nft.contains("tcp dport 22 accept"));
    }
}
