//! Multi-PHP FPM Setup & Monitoring (`agentd` only).
//! Allowlist ketat: 5.6, 7.4, 8.0, 8.1, 8.2, 8.3, 8.4, 8.5 — tanpa shell interpolation.

use proto::v1::PhpVersionStatusMsg;
use std::{path::Path, process::Command};

pub const SUPPORTED_PHP: &[&str] = &["8.5", "8.4", "8.3", "8.2", "8.1", "8.0", "7.4", "5.6"];

pub fn is_allowed_service(svc: &str) -> bool {
    matches!(
        svc,
        "nginx"
            | "php-fpm"
            | "postgresql"
            | "mariadb"
            | "redis"
            | "docker"
            | "php5.6-fpm"
            | "php7.4-fpm"
            | "php8.0-fpm"
            | "php8.1-fpm"
            | "php8.2-fpm"
            | "php8.3-fpm"
            | "php8.4-fpm"
            | "php8.5-fpm"
    )
}

pub fn list_php_versions(dry_run: bool) -> Vec<PhpVersionStatusMsg> {
    SUPPORTED_PHP
        .iter()
        .map(|ver| {
            let sock = format!("/run/php/php{ver}-fpm.sock");
            if dry_run {
                let installed = matches!(*ver, "8.4" | "8.5");
                return PhpVersionStatusMsg {
                    version: (*ver).into(),
                    installed,
                    service_status: if installed {
                        "active".into()
                    } else {
                        "not-installed".into()
                    },
                    socket_path: sock,
                };
            }
            let bin = format!("/usr/sbin/php-fpm{ver}");
            let installed = Path::new(&bin).exists();
            let svc = format!("php{ver}-fpm");
            let service_status = if !installed {
                "not-installed".into()
            } else {
                match Command::new("systemctl").args(["is-active", &svc]).output() {
                    Ok(o) => {
                        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                        if s.is_empty() {
                            "inactive".into()
                        } else {
                            s
                        }
                    }
                    Err(_) => "unknown".into(),
                }
            };
            PhpVersionStatusMsg {
                version: (*ver).into(),
                installed,
                service_status,
                socket_path: sock,
            }
        })
        .collect()
}

pub fn install_php_version(ver: &str, dry_run: bool) -> Result<String, String> {
    domain::site::validate_php_version(ver).map_err(|_| "versi PHP tidak didukung".to_string())?;
    if dry_run {
        return Ok(format!("php{ver}-fpm dipasang (dry-run)"));
    }
    let fpm_pkg = format!("php{ver}-fpm");
    let pkgs = [
        fpm_pkg.clone(),
        format!("php{ver}-mysql"),
        format!("php{ver}-curl"),
        format!("php{ver}-gd"),
        format!("php{ver}-mbstring"),
        format!("php{ver}-xml"),
        format!("php{ver}-zip"),
    ];

    let _ = Command::new("apt-get")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .args(["update", "-qq"])
        .output();

    let out = Command::new("apt-get")
        .env("DEBIAN_FRONTEND", "noninteractive")
        .args(["install", "-y", "-qq"])
        .args(&pkgs)
        .output()
        .map_err(|e| format!("gagal menjalankan apt-get: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "gagal memasang {fpm_pkg} (pastikan repo Ubuntu/ondrej mendukung PHP {ver}): {stderr}"
        ));
    }

    let _ = Command::new("systemctl")
        .args(["enable", "--now", &fpm_pkg])
        .output();
    Ok(format!(
        "{fpm_pkg} + ekstensi standar berhasil dipasang & aktif"
    ))
}
