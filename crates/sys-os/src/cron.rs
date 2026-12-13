//! Sinkronisasi Cron Job milik tenant (eksekusi sebagai user non-root `www-data`, bukan root).
use domain::host_sec::{validate_cron_command, validate_cron_schedule};
use domain::site::validate_tenant_name;
use std::{fs, path::Path};

pub fn sync_tenant_cron(
    base_dir: &Path,
    tenant: &str,
    jobs: &[(String, String)],
    dry_run: bool,
) -> Result<(), String> {
    validate_tenant_name(tenant).map_err(|e| e.to_string())?;
    let mut lines = vec![
        format!("# Managed by CPanelRust - tenant {tenant}"),
        "SHELL=/bin/sh".to_string(),
        "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
    ];
    for (sched, cmd) in jobs {
        validate_cron_schedule(sched).map_err(|e| e.to_string())?;
        validate_cron_command(cmd).map_err(|e| e.to_string())?;
        lines.push(format!("{sched} www-data {cmd}"));
    }
    let content = lines.join("\n") + "\n";

    let dir = base_dir.join("cpanelrust/cron.d");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("tenant-{tenant}")), &content).map_err(|e| e.to_string())?;

    if !dry_run {
        let sys_file = Path::new("/etc/cron.d").join(format!("cpanelrust-{tenant}"));
        if jobs.is_empty() {
            if sys_file.exists() {
                let _ = fs::remove_file(&sys_file);
            }
        } else {
            fs::write(&sys_file, &content)
                .map_err(|e| format!("gagal menulis /etc/cron.d: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&sys_file, fs::Permissions::from_mode(0o644));
            }
        }
    }
    Ok(())
}
