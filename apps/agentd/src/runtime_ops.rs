//! Kontrol runtime Node.js terisolasi via `agentd` tanpa membuka shell SSH ke user site (`site_*`).
//!
//! Security Invariants:
//! - Hanya mengizinkan `runtime_type == "nodejs"`.
//! - Validasi ketat `domain` (DNS label) dan `doc_root` (wajib berada di bawah `/var/www/` saat live).
//! - Allowlist aksi ketat: `"start" | "restart" | "stop" | "install_deps"`.
//! - Zero shell (`Command::new` langsung, dilarang `sh -c`).
//! - `npm install` dijalankan sebagai non-root user `www-data` dengan
//!   `--omit=dev --ignore-scripts --no-audit --no-fund` (blokir RCE `postinstall`).
//! - Timeout keras 90 detik, per-site concurrency lock (anti-OOM VPS), dan output dipotong <= 16 KB.

use std::{
    collections::HashSet,
    os::unix::{
        fs::{chown, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const MAX_OUTPUT_BYTES: usize = 16_384;
const NPM_TIMEOUT: Duration = Duration::from_secs(90);
const NPM_ARGS: &[&str] = &[
    "install",
    "--omit=dev",
    "--ignore-scripts",
    "--no-audit",
    "--no-fund",
];

static INSTALL_LOCKS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn install_locks() -> &'static Mutex<HashSet<String>> {
    INSTALL_LOCKS.get_or_init(|| Mutex::new(HashSet::new()))
}

#[derive(Debug)]
struct SiteInstallGuard {
    key: String,
}

impl SiteInstallGuard {
    fn acquire(site_key: &str) -> Result<Self, String> {
        let mut set = install_locks()
            .lock()
            .map_err(|_| "runtime_lock_poisoned".to_string())?;
        if !set.insert(site_key.to_string()) {
            return Err("install_deps_already_running".to_string());
        }
        Ok(Self {
            key: site_key.to_string(),
        })
    }
}

impl Drop for SiteInstallGuard {
    fn drop(&mut self) {
        if let Ok(mut set) = install_locks().lock() {
            set.remove(&self.key);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeAction {
    Start,
    Restart,
    Stop,
    InstallDeps,
}

impl RuntimeAction {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "start" => Ok(Self::Start),
            "restart" => Ok(Self::Restart),
            "stop" => Ok(Self::Stop),
            "install_deps" => Ok(Self::InstallDeps),
            _ => Err("invalid_runtime_action".to_string()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Restart => "restart",
            Self::Stop => "stop",
            Self::InstallDeps => "install_deps",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeStatusResult {
    pub service_name: String,
    pub active_state: String,
    pub has_package_json: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct RuntimeActionResult {
    pub action: String,
    pub active_state: String,
    pub output: String,
    pub message: String,
}

pub fn validate_nodejs_runtime(runtime_type: &str) -> Result<(), String> {
    if runtime_type.trim() == "nodejs" {
        Ok(())
    } else {
        Err("runtime_not_nodejs".to_string())
    }
}

pub fn validate_domain(raw: &str) -> Result<String, String> {
    let d = raw.trim().to_ascii_lowercase();
    if d.is_empty() || d.len() > 253 || d.starts_with('.') || d.ends_with('.') || d.contains("..") {
        return Err("invalid_domain".to_string());
    }
    for label in d.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("invalid_domain".to_string());
        }
    }
    Ok(d)
}

pub fn validate_doc_root(raw: &str, dry_run: bool) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains("..") {
        return Err("invalid_doc_root".to_string());
    }
    let p = Path::new(trimmed);
    if !p.is_absolute() {
        return Err("invalid_doc_root".to_string());
    }
    if dry_run {
        return Ok(p.to_path_buf());
    }
    let canon = std::fs::canonicalize(p).map_err(|_| "doc_root_not_found".to_string())?;
    let www_root =
        std::fs::canonicalize("/var/www").map_err(|_| "www_root_missing".to_string())?;
    if !canon.starts_with(&www_root) || !canon.is_dir() {
        return Err("doc_root_outside_allowed_base".to_string());
    }
    Ok(canon)
}

pub fn truncate_output(raw: &str, max_bytes: usize) -> String {
    if raw.len() <= max_bytes {
        return raw.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n...[output dipotong]", &raw[..end])
}

fn query_systemd_state(unit: &str) -> String {
    match Command::new("systemctl")
        .args(["is-active", unit])
        .output()
    {
        Ok(out) => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                "unknown".to_string()
            } else {
                s
            }
        }
        Err(_) => "unknown".to_string(),
    }
}

fn resolve_www_data_ids() -> Result<(u32, u32), String> {
    let uid_out = Command::new("id")
        .args(["-u", "www-data"])
        .output()
        .map_err(|e| format!("gagal resolve uid www-data: {e}"))?;
    let gid_out = Command::new("id")
        .args(["-g", "www-data"])
        .output()
        .map_err(|e| format!("gagal resolve gid www-data: {e}"))?;
    if !uid_out.status.success() || !gid_out.status.success() {
        return Err("www_data_user_not_found".to_string());
    }
    let uid: u32 = String::from_utf8_lossy(&uid_out.stdout)
        .trim()
        .parse()
        .map_err(|_| "invalid_www_data_uid".to_string())?;
    let gid: u32 = String::from_utf8_lossy(&gid_out.stdout)
        .trim()
        .parse()
        .map_err(|_| "invalid_www_data_gid".to_string())?;
    Ok((uid, gid))
}

const NPM_CACHE_DIR: &str = "/var/cache/cpanelrust-npm";

fn ensure_www_data_cache_dir(path: &Path, uid: u32, gid: u32) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("gagal membuat cache dir npm: {e}"))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("gagal set permission cache dir npm: {e}"))?;
    chown(path, Some(uid), Some(gid))
        .map_err(|e| format!("gagal set ownership cache dir npm: {e}"))?;
    Ok(())
}

fn find_npm_binary() -> Result<PathBuf, String> {
    for cand in ["/usr/bin/npm", "/usr/local/bin/npm"] {
        let p = Path::new(cand);
        if p.exists() {
            return Ok(p.to_path_buf());
        }
    }
    Err("npm_binary_not_found".to_string())
}

pub fn get_runtime_status(
    domain: &str,
    doc_root: &str,
    runtime_type: &str,
    dry_run: bool,
) -> Result<RuntimeStatusResult, String> {
    validate_nodejs_runtime(runtime_type)?;
    let dom = validate_domain(domain)?;
    let root = validate_doc_root(doc_root, dry_run)?;
    let service_name = format!("site-{dom}.service");
    let has_package_json = root.join("package.json").is_file();
    let active_state = if dry_run {
        "active".to_string()
    } else {
        query_systemd_state(&service_name)
    };
    let message = if dry_run {
        format!("[dry-run] status {service_name}: {active_state}")
    } else {
        format!("{service_name}: {active_state}")
    };
    Ok(RuntimeStatusResult {
        service_name,
        active_state,
        has_package_json,
        message,
    })
}

pub fn execute_runtime_action(
    site_id: &str,
    domain: &str,
    doc_root: &str,
    runtime_type: &str,
    action_raw: &str,
    dry_run: bool,
) -> Result<RuntimeActionResult, String> {
    validate_nodejs_runtime(runtime_type)?;
    let dom = validate_domain(domain)?;
    let action = RuntimeAction::parse(action_raw)?;
    let root = validate_doc_root(doc_root, dry_run)?;
    let service_name = format!("site-{dom}.service");

    match action {
        RuntimeAction::Start | RuntimeAction::Restart | RuntimeAction::Stop => {
            if dry_run {
                let state = match action {
                    RuntimeAction::Stop => "inactive",
                    _ => "active",
                };
                return Ok(RuntimeActionResult {
                    action: action.as_str().to_string(),
                    active_state: state.to_string(),
                    output: format!("[dry-run] systemctl {} {}", action.as_str(), service_name),
                    message: format!("[dry-run] {} {} berhasil", action.as_str(), service_name),
                });
            }
            let out = Command::new("systemctl")
                .args([action.as_str(), &service_name])
                .output()
                .map_err(|e| format!("gagal menjalankan systemctl: {e}"))?;
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let output = truncate_output(combined.trim(), MAX_OUTPUT_BYTES);
            let active_state = query_systemd_state(&service_name);
            if !out.status.success() {
                return Err(format!(
                    "systemctl {} gagal (state={}): {}",
                    action.as_str(),
                    active_state,
                    output
                ));
            }
            Ok(RuntimeActionResult {
                action: action.as_str().to_string(),
                active_state: active_state.clone(),
                output,
                message: format!("{} {} selesai (status: {})", action.as_str(), service_name, active_state),
            })
        }
        RuntimeAction::InstallDeps => {
            let lock_key = if site_id.trim().is_empty() {
                dom.as_str()
            } else {
                site_id.trim()
            };
            let _guard = SiteInstallGuard::acquire(lock_key)?;

            if !root.join("package.json").is_file() {
                return Err("package_json_not_found".to_string());
            }
            if dry_run {
                return Ok(RuntimeActionResult {
                    action: action.as_str().to_string(),
                    active_state: "active".to_string(),
                    output: format!("[dry-run] npm {} di {}", NPM_ARGS.join(" "), root.display()),
                    message: "[dry-run] install dependensi Node.js berhasil".to_string(),
                });
            }

            let npm_bin = find_npm_binary()?;
            let (uid, gid) = resolve_www_data_ids()?;
            let cache_dir = Path::new(NPM_CACHE_DIR);
            ensure_www_data_cache_dir(cache_dir, uid, gid)?;

            let mut child = Command::new(&npm_bin)
                .args(NPM_ARGS)
                .current_dir(&root)
                .env_clear()
                .env("PATH", "/usr/local/bin:/usr/bin:/bin")
                .env("HOME", cache_dir)
                .env("npm_config_cache", cache_dir)
                .env("NODE_ENV", "production")
                .uid(uid)
                .gid(gid)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("gagal menjalankan npm: {e}"))?;

            let start = Instant::now();
            let status = loop {
                if let Some(st) = child
                    .try_wait()
                    .map_err(|e| format!("gagal memantau proses npm: {e}"))?
                {
                    break st;
                }
                if start.elapsed() >= NPM_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("npm_install_timeout_90s".to_string());
                }
                std::thread::sleep(Duration::from_millis(150));
            };

            let out = child
                .wait_with_output()
                .map_err(|e| format!("gagal membaca output npm: {e}"))?;
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let output = truncate_output(combined.trim(), MAX_OUTPUT_BYTES);
            let active_state = query_systemd_state(&service_name);
            if !status.success() {
                return Err(format!("npm install gagal: {}", output));
            }
            Ok(RuntimeActionResult {
                action: action.as_str().to_string(),
                active_state,
                output,
                message: "Dependensi Node.js terpasang aman (--omit=dev --ignore-scripts)".to_string(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_domain_and_runtime_strictly() {
        assert!(validate_nodejs_runtime("nodejs").is_ok());
        assert!(validate_nodejs_runtime("wordpress").is_err());
        assert!(validate_nodejs_runtime("php").is_err());
        assert_eq!(validate_domain("TesNode.Webmu.Dev").unwrap(), "tesnode.webmu.dev");
        assert!(validate_domain("../etc/passwd").is_err());
        assert!(validate_domain("bad;cmd.com").is_err());
        assert!(validate_domain("-bad.com").is_err());
    }

    #[test]
    fn validates_action_allowlist() {
        assert_eq!(RuntimeAction::parse("start").unwrap(), RuntimeAction::Start);
        assert_eq!(RuntimeAction::parse("restart").unwrap(), RuntimeAction::Restart);
        assert_eq!(RuntimeAction::parse("stop").unwrap(), RuntimeAction::Stop);
        assert_eq!(
            RuntimeAction::parse("install_deps").unwrap(),
            RuntimeAction::InstallDeps
        );
        assert!(RuntimeAction::parse("rm -rf /").is_err());
        assert!(RuntimeAction::parse("exec").is_err());
    }

    #[test]
    fn blocks_doc_root_traversal_and_relative_paths() {
        assert!(validate_doc_root("relative/path", true).is_err());
        assert!(validate_doc_root("/var/www/../etc", true).is_err());
        assert!(validate_doc_root("/var/www/site\0bad", true).is_err());
        assert!(validate_doc_root("/var/www/tes/site/public", true).is_ok());
    }

    #[test]
    fn truncates_large_output_safely() {
        let s = "a".repeat(20_000);
        let t = truncate_output(&s, MAX_OUTPUT_BYTES);
        assert!(t.len() < 17_000);
        assert!(t.contains("output dipotong"));
    }

    #[test]
    fn dry_run_install_deps_requires_package_json_and_respects_lock() {
        let tmp = std::env::temp_dir().join("cpanelrust_rt_ops_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path_str = tmp.to_string_lossy().to_string();

        // Tanpa package.json harus ditolak
        let err = execute_runtime_action("site-1", "app.example.com", &path_str, "nodejs", "install_deps", true)
            .unwrap_err();
        assert_eq!(err, "package_json_not_found");

        // Dengan package.json berhasil dalam dry-run
        std::fs::write(tmp.join("package.json"), r#"{"name":"demo"}"#).unwrap();
        let res = execute_runtime_action("site-1", "app.example.com", &path_str, "nodejs", "install_deps", true)
            .unwrap();
        assert!(res.output.contains("--ignore-scripts"));
        assert!(res.output.contains("--omit=dev"));

        // Lock per site mencegah eksekusi paralel
        let _g = SiteInstallGuard::acquire("site-lock-test").unwrap();
        assert_eq!(
            SiteInstallGuard::acquire("site-lock-test").unwrap_err(),
            "install_deps_already_running"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
