use std::{fs, io, os::unix::fs::PermissionsExt, path::Path};
use tokio::net::UnixListener;

/// Bind Unix Domain Socket dengan membersihkan socket lama dan mengunci izin ke `0660`.
/// Tanpa `unsafe`.
pub fn bind_uds(path: &Path) -> io::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    if path.exists() {
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}
