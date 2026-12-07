//! Sinkronisasi Cron Job milik tenant (eksekusi sebagai UID tenant, bukan root).
use domain::host_sec::{validate_cron_command, validate_cron_schedule};
use domain::site::validate_tenant_name;
use std::{fs, path::Path};

pub fn sync_tenant_cron(
    base_dir: &Path,
    tenant: &str,
    jobs: &[(String, String)],
) -> Result<(), String> {
    validate_tenant_name(tenant).map_err(|e| e.to_string())?;
    let mut lines = vec![format!("# Managed by CPanelRust - tenant {tenant}")];
    for (sched, cmd) in jobs {
        validate_cron_schedule(sched).map_err(|e| e.to_string())?;
        validate_cron_command(cmd).map_err(|e| e.to_string())?;
        lines.push(format!("{sched} {tenant} {cmd}"));
    }
    let dir = base_dir.join("cpanelrust/cron.d");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(
        dir.join(format!("tenant-{tenant}")),
        lines.join("\n") + "\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
