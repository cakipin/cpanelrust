use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ProxyError {
    #[error("validasi domain/parameter gagal: {0}")]
    Validation(String),
    #[error("I/O gagal: {0}")]
    Io(#[from] std::io::Error),
    #[error("render template gagal: {0}")]
    Template(#[from] templates::TemplateError),
    #[error("validasi sintaks nginx gagal: {0}")]
    SyntaxValidation(String),
    #[error("ACME/DNS API gagal: {0}")]
    Acme(String),
}

/// Atomic write (`REL-06`): tulis file temp saudara -> `sync_all()` -> `rename()`.
pub fn atomic_write(path: &Path, content: &[u8], mode: Option<u32>) -> Result<(), ProxyError> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path tanpa parent")
    })?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".tmp-{}", Uuid::new_v4()));
    let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    f.write_all(content)?;
    f.sync_all()?;
    if let Some(m) = mode {
        fs::set_permissions(&tmp, fs::Permissions::from_mode(m))?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_06_atomic_write_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("sites-enabled/app.conf");
        atomic_write(&target, b"v1", None).unwrap();
        atomic_write(&target, b"v2", Some(0o644)).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "v2");
        let entries: Vec<_> = fs::read_dir(target.parent().unwrap()).unwrap().collect();
        assert_eq!(entries.len(), 1);
    }
}
