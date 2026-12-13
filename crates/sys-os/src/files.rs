//! File Manager terisolasi (`SEC-T04`): anti path-traversal, anti symlink-escape, batas 512 KB.
use domain::host_sec::validate_rel_path;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::UNIX_EPOCH,
};
use thiserror::Error;

const MAX_FILE_BYTES: usize = 512 * 1024;
const MAX_COPY_ENTRIES: usize = 200;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("path tidak diizinkan: {0}")]
    ForbiddenPath(String),
    #[error("ukuran file melebihi batas 512 KB")]
    TooLarge,
    #[error("perintah arsip gagal: {0}")]
    ArchiveFailed(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: String,
    pub modified_at: i64,
}

fn ensure_within(root: &Path, candidate: &Path) -> Result<(), FileError> {
    if !candidate.starts_with(root) {
        return Err(FileError::ForbiddenPath(
            "symlink/traversal keluar dari doc_root".into(),
        ));
    }
    Ok(())
}

pub fn safe_resolve(root: &Path, rel: &str, must_exist: bool) -> Result<PathBuf, FileError> {
    let clean = rel.trim();
    if !clean.is_empty() {
        validate_rel_path(clean).map_err(|e| FileError::ForbiddenPath(e.to_string()))?;
    }
    fs::create_dir_all(root)?;
    let canon_root = fs::canonicalize(root)?;
    if clean.is_empty() {
        return Ok(canon_root);
    }
    let joined = canon_root.join(clean);
    if must_exist || joined.exists() {
        let canon_target = fs::canonicalize(&joined)?;
        ensure_within(&canon_root, &canon_target)?;
        Ok(canon_target)
    } else {
        let parent = joined
            .parent()
            .ok_or_else(|| FileError::ForbiddenPath("parent tidak valid".into()))?;
        fs::create_dir_all(parent)?;
        let canon_parent = fs::canonicalize(parent)?;
        ensure_within(&canon_root, &canon_parent)?;
        let file_name = joined
            .file_name()
            .ok_or_else(|| FileError::ForbiddenPath("nama file kosong".into()))?;
        Ok(canon_parent.join(file_name))
    }
}

fn format_permissions(meta: &fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        format!("{:04o}", meta.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        if meta.is_dir() {
            "0755".to_string()
        } else {
            "0644".to_string()
        }
    }
}

fn modified_epoch(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

pub fn list_dir(root: &Path, rel: &str) -> Result<Vec<FileEntry>, FileError> {
    let dir = safe_resolve(root, rel, true)?;
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        out.push(FileEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_dir: meta.is_dir(),
            size: meta.len(),
            permissions: format_permissions(&meta),
            modified_at: modified_epoch(&meta),
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

pub fn read_file(root: &Path, rel: &str) -> Result<String, FileError> {
    let target = safe_resolve(root, rel, true)?;
    let meta = fs::metadata(&target)?;
    if usize::try_from(meta.len()).unwrap_or(usize::MAX) > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    let bytes = fs::read(&target)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn write_file(root: &Path, rel: &str, content: &str) -> Result<(), FileError> {
    if content.len() > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    let target = safe_resolve(root, rel, false)?;
    fs::write(&target, content.as_bytes())?;
    Ok(())
}

pub fn create_dir(root: &Path, rel: &str) -> Result<(), FileError> {
    if rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath("nama folder wajib diisi".into()));
    }
    let target = safe_resolve(root, rel, false)?;
    fs::create_dir_all(&target)?;
    Ok(())
}

pub fn delete_entry(root: &Path, rel: &str) -> Result<(), FileError> {
    if rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath(
            "dilarang menghapus root directory".into(),
        ));
    }
    let target = safe_resolve(root, rel, true)?;
    if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }
    Ok(())
}

pub fn rename_entry(root: &Path, from_rel: &str, to_rel: &str) -> Result<(), FileError> {
    if from_rel.trim().is_empty() || to_rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath(
            "path asal dan tujuan wajib diisi".into(),
        ));
    }
    let from = safe_resolve(root, from_rel, true)?;
    let to = safe_resolve(root, to_rel, false)?;
    if from.is_dir() && to.starts_with(&from) {
        return Err(FileError::ForbiddenPath(
            "tujuan tidak boleh berada di dalam folder asal".into(),
        ));
    }
    fs::rename(&from, &to)?;
    Ok(())
}

fn copy_recursive(src: &Path, dst: &Path, count: &mut usize) -> Result<(), FileError> {
    *count += 1;
    if *count > MAX_COPY_ENTRIES {
        return Err(FileError::ForbiddenPath(
            "jumlah item copy melebihi batas 200 entri".into(),
        ));
    }
    let meta = fs::symlink_metadata(src)?;
    if meta.file_type().is_symlink() {
        return Err(FileError::ForbiddenPath("symlink tidak diizinkan".into()));
    }
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()), count)?;
        }
    } else {
        if usize::try_from(meta.len()).unwrap_or(usize::MAX) > MAX_FILE_BYTES {
            return Err(FileError::TooLarge);
        }
        fs::copy(src, dst)?;
    }
    Ok(())
}

pub fn copy_entry(root: &Path, from_rel: &str, to_rel: &str) -> Result<(), FileError> {
    if from_rel.trim().is_empty() || to_rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath(
            "path asal dan tujuan wajib diisi".into(),
        ));
    }
    let from = safe_resolve(root, from_rel, true)?;
    let to = safe_resolve(root, to_rel, false)?;
    if from.is_dir() && to.starts_with(&from) {
        return Err(FileError::ForbiddenPath(
            "tujuan copy tidak boleh berada di dalam folder asal".into(),
        ));
    }
    let mut count = 0usize;
    copy_recursive(&from, &to, &mut count)
}

pub fn chmod_entry(root: &Path, rel: &str, mode: u32) -> Result<(), FileError> {
    if rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath("path wajib diisi".into()));
    }
    if mode > 0o777 {
        return Err(FileError::ForbiddenPath("mode oktal maksimal 0777".into()));
    }
    let target = safe_resolve(root, rel, true)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&target, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = target;
    }
    Ok(())
}

pub fn compress_entry(root: &Path, source_rel: &str, archive_rel: &str) -> Result<(), FileError> {
    if source_rel.trim().is_empty() || archive_rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath(
            "path sumber dan arsip wajib diisi".into(),
        ));
    }
    if !(archive_rel.ends_with(".tar.gz") || archive_rel.ends_with(".tgz")) {
        return Err(FileError::ForbiddenPath(
            "ekstensi arsip wajib .tar.gz atau .tgz".into(),
        ));
    }
    let source = safe_resolve(root, source_rel, true)?;
    let archive = safe_resolve(root, archive_rel, false)?;
    let parent = source
        .parent()
        .ok_or_else(|| FileError::ForbiddenPath("parent tidak valid".into()))?;
    let name = source
        .file_name()
        .ok_or_else(|| FileError::ForbiddenPath("nama sumber kosong".into()))?;
    let out = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(parent)
        .arg(name)
        .output()?;
    if !out.status.success() {
        return Err(FileError::ArchiveFailed(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

pub fn extract_entry(root: &Path, archive_rel: &str, dest_rel: &str) -> Result<(), FileError> {
    if archive_rel.trim().is_empty() {
        return Err(FileError::ForbiddenPath("path arsip wajib diisi".into()));
    }
    let archive = safe_resolve(root, archive_rel, true)?;
    let dest = safe_resolve(root, dest_rel, false)?;
    fs::create_dir_all(&dest)?;

    let verbose = Command::new("tar").arg("-tvzf").arg(&archive).output()?;
    if !verbose.status.success() {
        return Err(FileError::ArchiveFailed(
            String::from_utf8_lossy(&verbose.stderr).trim().to_string(),
        ));
    }
    for line in String::from_utf8_lossy(&verbose.stdout).lines() {
        if line.starts_with('l') || line.starts_with('h') {
            return Err(FileError::ForbiddenPath(
                "arsip mengandung symlink/hardlink yang dilarang".into(),
            ));
        }
    }

    let listing = Command::new("tar").arg("-tzf").arg(&archive).output()?;
    if !listing.status.success() {
        return Err(FileError::ArchiveFailed(
            String::from_utf8_lossy(&listing.stderr).trim().to_string(),
        ));
    }
    for raw_entry in String::from_utf8_lossy(&listing.stdout).lines() {
        let trimmed = raw_entry.trim().trim_end_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        let cleaned = trimmed.strip_prefix("./").unwrap_or(trimmed);
        if cleaned.starts_with('/') || cleaned.split('/').any(|seg| seg == "..") {
            return Err(FileError::ForbiddenPath(
                "zip-slip terdeteksi pada arsip".into(),
            ));
        }
        validate_rel_path(cleaned).map_err(|e| FileError::ForbiddenPath(e.to_string()))?;
    }

    let extract = Command::new("tar")
        .arg("--no-same-owner")
        .arg("--no-same-permissions")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&dest)
        .output()?;
    if !extract.status.success() {
        return Err(FileError::ArchiveFailed(
            String::from_utf8_lossy(&extract.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_t04_blocks_traversal_and_symlink_escape() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        let outside = dir.path().join("secret.txt");
        fs::write(&outside, "RAHASIA").unwrap();
        fs::create_dir_all(&root).unwrap();

        assert!(read_file(&root, "../secret.txt").is_err());

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("link.txt")).unwrap();
            assert!(
                read_file(&root, "link.txt").is_err(),
                "SEC-T04: symlink escape wajib ditolak"
            );
        }

        write_file(&root, "index.html", "<h1>OK</h1>").unwrap();
        assert_eq!(read_file(&root, "index.html").unwrap(), "<h1>OK</h1>");
        assert!(create_dir(&root, "../evil").is_err());
        create_dir(&root, "assets/css").unwrap();
        assert!(root.join("assets/css").is_dir());

        copy_entry(&root, "index.html", "assets/index_copy.html").unwrap();
        assert!(copy_entry(&root, "index.html", "../evil.html").is_err());
        rename_entry(&root, "assets/index_copy.html", "assets/index_moved.html").unwrap();
        assert!(rename_entry(&root, "assets/index_moved.html", "../evil.html").is_err());

        chmod_entry(&root, "index.html", 0o644).unwrap();
        assert!(chmod_entry(&root, "index.html", 0o4777).is_err());

        compress_entry(&root, "assets", "assets.tar.gz").unwrap();
        assert!(compress_entry(&root, "assets", "../evil.tar.gz").is_err());
        extract_entry(&root, "assets.tar.gz", "unpacked").unwrap();
        assert!(root.join("unpacked/assets/index_moved.html").is_file());
        assert!(extract_entry(&root, "assets.tar.gz", "../evil_out").is_err());

        let listed = list_dir(&root, "").unwrap();
        assert!(listed
            .iter()
            .any(|e| e.name == "index.html" && !e.permissions.is_empty()));
    }
}
