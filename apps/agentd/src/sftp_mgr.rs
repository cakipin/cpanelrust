//! Provisioning & pencabutan akun SFTP/SSH terisolasi (non-shell `internal-sftp`)
//! di host Linux melalui `/etc/ssh/sshd_config.d/90-cpanelrust-sftp.conf` + `sshd -t` rollback.
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SFTP_CONF_PATH: &str = "/etc/ssh/sshd_config.d/90-cpanelrust-sftp.conf";

const RESERVED_USERS: &[&str] = &[
    "root",
    "www-data",
    "postgres",
    "mysql",
    "mariadb",
    "nginx",
    "ubuntu",
    "admin",
    "cakipin79",
    "rustpanel",
    "daemon",
    "bin",
    "sys",
    "sync",
    "games",
    "man",
    "lp",
    "mail",
    "news",
    "uucp",
    "proxy",
    "backup",
    "nobody",
    "sshd",
    "systemd-network",
    "systemd-resolve",
    "messagebus",
    "syslog",
    "_apt",
];

pub fn validate_sftp_username(raw: &str) -> Result<String, String> {
    let u = raw.trim().to_lowercase();
    if u.len() < 3 || u.len() > 32 {
        return Err("invalid_sftp_username".into());
    }
    let bytes = u.as_bytes();
    if !bytes[0].is_ascii_lowercase() {
        return Err("invalid_sftp_username".into());
    }
    if !u
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err("invalid_sftp_username".into());
    }
    if RESERVED_USERS.contains(&u.as_str()) {
        return Err("reserved_system_username".into());
    }
    Ok(u)
}

pub fn validate_home_dir(raw: &str) -> Result<String, String> {
    let p = raw.trim().trim_end_matches('/').to_string();
    if !p.starts_with("/var/www/")
        || p.len() > 240
        || p.contains("..")
        || p.chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\'' | ';' | '`' | '$' | '\\' | ' '))
    {
        return Err("invalid_sftp_home_dir".into());
    }
    Ok(p)
}

fn split_chroot_and_start(home_dir: &str) -> (String, String) {
    // home_dir tervalidasi berawal `/var/www/<tenant>/<domain>[/public[/subpath]]`
    let parts: Vec<&str> = home_dir.trim_matches('/').split('/').collect();
    if parts.len() >= 4 && parts[0] == "var" && parts[1] == "www" {
        let chroot = format!("/var/www/{}/{}", parts[2], parts[3]);
        let rel = if parts.len() > 4 {
            format!("/{}", parts[4..].join("/"))
        } else {
            "/".to_string()
        };
        (chroot, rel)
    } else {
        (home_dir.to_string(), "/".to_string())
    }
}

fn upsert_match_block(existing: &str, username: &str, home_dir: &str) -> String {
    let cleaned = remove_match_block(existing, username);
    let (chroot_dir, rel_start) = split_chroot_and_start(home_dir);
    let block = format!(
        "# BEGIN CPANELRUST_SFTP {username}\n\
Match User {username}\n\
    ChrootDirectory {chroot_dir}\n\
    PasswordAuthentication yes\n\
    KbdInteractiveAuthentication no\n\
    ForceCommand internal-sftp -d {rel_start}\n\
    AllowTcpForwarding no\n\
    X11Forwarding no\n\
    PermitTunnel no\n\
# END CPANELRUST_SFTP {username}\n"
    );
    if cleaned.trim().is_empty() {
        block
    } else {
        format!("{}\n{block}", cleaned.trim_end())
    }
}

fn remove_match_block(existing: &str, username: &str) -> String {
    let begin = format!("# BEGIN CPANELRUST_SFTP {username}");
    let end = format!("# END CPANELRUST_SFTP {username}");
    let mut out = Vec::new();
    let mut skipping = false;
    for line in existing.lines() {
        if line.trim() == begin {
            skipping = true;
            continue;
        }
        if skipping {
            if line.trim() == end {
                skipping = false;
            }
            continue;
        }
        out.push(line);
    }
    let joined = out.join("\n").trim().to_string();
    if joined.is_empty() {
        String::new()
    } else {
        format!("{joined}\n")
    }
}

fn reload_sshd_with_rollback(conf_path: &Path, prev: Option<String>) -> Result<(), String> {
    let test = Command::new("sshd")
        .arg("-t")
        .output()
        .map_err(|e| format!("sshd -t gagal dijalankan: {e}"))?;
    if !test.status.success() {
        match prev {
            Some(old) => {
                let _ = fs::write(conf_path, old);
            }
            None => {
                let _ = fs::remove_file(conf_path);
            }
        }
        return Err(format!(
            "sshd -t gagal (rollback otomatis): {}",
            String::from_utf8_lossy(&test.stderr).trim()
        ));
    }
    let reload = Command::new("systemctl").args(["reload", "ssh"]).output();
    let ok = reload.as_ref().map(|o| o.status.success()).unwrap_or(false);
    if !ok {
        let fallback = Command::new("systemctl").args(["reload", "sshd"]).output();
        if !fallback
            .as_ref()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Err("gagal reload service ssh/sshd".into());
        }
    }
    Ok(())
}

pub fn provision_sftp_user(
    username: &str,
    password: &str,
    home_dir: &str,
    dry_run: bool,
) -> Result<String, String> {
    let uname = validate_sftp_username(username)?;
    let home = validate_home_dir(home_dir)?;
    if password.len() < 8 || password.contains('\n') || password.contains('\r') {
        return Err("invalid_sftp_password".into());
    }
    if dry_run {
        return Ok(format!("dry-run: SFTP user {uname} aktif di {home}"));
    }

    fs::create_dir_all(&home).map_err(|e| format!("gagal membuat direktori {home}: {e}"))?;

    // Buat OS user non-shell jika belum ada
    let exists = Command::new("id")
        .arg(&uname)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !exists {
        let add = Command::new("useradd")
            .args([
                "-M",
                "-d",
                &home,
                "-g",
                "www-data",
                "-s",
                "/usr/sbin/nologin",
                &uname,
            ])
            .output()
            .map_err(|e| format!("useradd gagal dijalankan: {e}"))?;
        if !add.status.success() {
            return Err(format!(
                "useradd gagal: {}",
                String::from_utf8_lossy(&add.stderr).trim()
            ));
        }
    } else {
        let _ = Command::new("usermod")
            .args([
                "-d",
                &home,
                "-g",
                "www-data",
                "-s",
                "/usr/sbin/nologin",
                &uname,
            ])
            .output();
    }

    // Set password aman via stdin `chpasswd` (tidak pernah tampil di argumen proses)
    let mut chp = Command::new("chpasswd")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("chpasswd gagal dijalankan: {e}"))?;
    if let Some(mut stdin) = chp.stdin.take() {
        stdin
            .write_all(format!("{uname}:{password}\n").as_bytes())
            .map_err(|e| format!("gagal menulis stdin chpasswd: {e}"))?;
    }
    let chp_out = chp
        .wait_with_output()
        .map_err(|e| format!("chpasswd error: {e}"))?;
    if !chp_out.status.success() {
        return Err(format!(
            "chpasswd gagal: {}",
            String::from_utf8_lossy(&chp_out.stderr).trim()
        ));
    }

    // Syarat mutlak OpenSSH ChrootDirectory: /var/www, /var/www/<tenant>, & chroot_dir wajib root:root 0755
    let (chroot_dir, _) = split_chroot_and_start(&home);
    let chroot_path = Path::new(&chroot_dir);
    if let Some(tenant_dir) = chroot_path.parent() {
        let _ = Command::new("chown")
            .args(["root:root", &tenant_dir.to_string_lossy()])
            .output();
        let _ = Command::new("chmod")
            .args(["0755", &tenant_dir.to_string_lossy()])
            .output();
    }
    let _ = Command::new("chown")
        .args(["root:root", &chroot_dir])
        .output();
    let _ = Command::new("chmod").args(["0755", &chroot_dir]).output();

    // Pastikan grup www-data dapat menulis di direktori public/subpath
    let _ = Command::new("chgrp")
        .args(["-R", "www-data", &home])
        .output();
    let _ = Command::new("chmod").args(["-R", "g+rwX", &home]).output();

    // Tulis blok Match User terisolasi + validasi sshd -t + reload
    let conf_path = Path::new(SFTP_CONF_PATH);
    if let Some(parent) = conf_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("gagal membuat sshd_config.d: {e}"))?;
    }
    let prev = fs::read_to_string(conf_path).ok();
    let next = upsert_match_block(prev.as_deref().unwrap_or(""), &uname, &home);
    fs::write(conf_path, next).map_err(|e| format!("gagal menulis {SFTP_CONF_PATH}: {e}"))?;
    reload_sshd_with_rollback(conf_path, prev)?;

    Ok(format!("SFTP user {uname} aktif (Port 22, home: {home})"))
}

pub fn delete_sftp_user(username: &str, dry_run: bool) -> Result<String, String> {
    let uname = validate_sftp_username(username)?;
    if dry_run {
        return Ok(format!("dry-run: SFTP user {uname} dihapus"));
    }

    let conf_path = Path::new(SFTP_CONF_PATH);
    if conf_path.exists() {
        let prev = fs::read_to_string(conf_path).ok();
        let next = remove_match_block(prev.as_deref().unwrap_or(""), &uname);
        if next.is_empty() {
            let _ = fs::remove_file(conf_path);
        } else {
            fs::write(conf_path, next)
                .map_err(|e| format!("gagal memperbarui {SFTP_CONF_PATH}: {e}"))?;
        }
        reload_sshd_with_rollback(conf_path, prev)?;
    }

    // Hentikan sesi SFTP aktif user sebelum menghapus akun OS
    let _ = Command::new("pkill").args(["-9", "-u", &uname]).output();
    let del = Command::new("userdel").args(["-f", &uname]).output();
    if let Ok(o) = del {
        if !o.status.success() {
            let err = String::from_utf8_lossy(&o.stderr);
            if !err.contains("does not exist") {
                return Err(format!("userdel gagal: {}", err.trim()));
            }
        }
    }

    Ok(format!("SFTP user {uname} dicabut dari sistem"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_reserved_and_malformed_usernames() {
        assert!(validate_sftp_username("root").is_err());
        assert!(validate_sftp_username("www-data").is_err());
        assert!(validate_sftp_username("cakipin79").is_err());
        assert!(validate_sftp_username("ab").is_err());
        assert!(validate_sftp_username("bad;user").is_err());
        assert_eq!(validate_sftp_username("tes_ssh").unwrap(), "tes_ssh");
    }

    #[test]
    fn rejects_path_traversal_home_dir() {
        assert!(validate_home_dir("/etc/passwd").is_err());
        assert!(validate_home_dir("/var/www/tes/../etc").is_err());
        assert!(validate_home_dir("/var/www/tes/site.dev/public;id").is_err());
        assert_eq!(
            validate_home_dir("/var/www/tes/teswp.webmu.dev/public/").unwrap(),
            "/var/www/tes/teswp.webmu.dev/public"
        );
    }

    #[test]
    fn match_block_upsert_and_remove_cleanly() {
        let a = upsert_match_block("", "tes_ssh", "/var/www/tes/a/public");
        assert!(a.contains("Match User tes_ssh"));
        assert!(a.contains("ChrootDirectory /var/www/tes/a"));
        assert!(a.contains("ForceCommand internal-sftp -d /public"));
        let b = upsert_match_block(&a, "other_sftp", "/var/www/tes/b/public/uploads");
        assert!(b.contains("Match User tes_ssh"));
        assert!(b.contains("ChrootDirectory /var/www/tes/b"));
        assert!(b.contains("ForceCommand internal-sftp -d /public/uploads"));
        let c = remove_match_block(&b, "tes_ssh");
        assert!(!c.contains("Match User tes_ssh"));
        assert!(c.contains("Match User other_sftp"));
    }
}
