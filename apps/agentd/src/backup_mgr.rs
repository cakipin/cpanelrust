//! Real Backup Engine (`agentd`): dump MariaDB/PostgreSQL + arsip `/var/www` + SHA-256 + upload Cloudflare R2 (S3) / Local.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct BackupExecSpec {
    pub target_type: String,
    pub endpoint: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub retention_days: u32,
    pub mariadb_dbs: Vec<String>,
    pub postgres_dbs: Vec<String>,
}

pub struct BackupExecOutcome {
    pub size_bytes: u64,
    pub sha256: String,
    pub archive_name: String,
    pub message: String,
}

/// Pecah `https://<account_id>.r2.cloudflarestorage.com/<bucket>[/prefix]` menjadi `(endpoint_url, bucket_path)`.
pub fn parse_s3_endpoint(raw: &str) -> Result<(String, String), String> {
    let s = raw.trim().trim_end_matches('/');
    let rest = s
        .strip_prefix("https://")
        .ok_or_else(|| "endpoint S3/R2 wajib diawali https://".to_string())?;
    let mut parts = rest.splitn(2, '/');
    let host = parts.next().unwrap_or("").trim();
    let bucket_path = parts.next().unwrap_or("").trim_matches('/');
    if host.is_empty() || host.contains(char::is_whitespace) || bucket_path.is_empty() {
        return Err(
            "format endpoint R2/S3 wajib https://<host>/<bucket> (contoh: https://<ACCOUNT_ID>.r2.cloudflarestorage.com/cpanelrust-backups)"
                .into(),
        );
    }
    Ok((format!("https://{host}"), bucket_path.to_string()))
}

fn safe_db_ident(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

fn select_old_backups(names: Vec<String>, keep: usize) -> Vec<String> {
    let mut backups: Vec<String> = names
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with("cpanelrust-backup-") && s.ends_with(".tar.gz"))
        .collect();
    backups.sort_by(|a, b| b.cmp(a));
    backups.into_iter().skip(keep.max(1)).collect()
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| format!("sha256sum gagal: {e}"))?;
    if !out.status.success() {
        return Err("sha256sum gagal menghitung checksum arsip".into());
    }
    let hex = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    if hex.len() != 64 {
        return Err("output sha256sum tidak valid".into());
    }
    Ok(hex)
}

pub fn execute_backup(dry_run: bool, spec: &BackupExecSpec) -> Result<BackupExecOutcome, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();
    let archive_name = format!("cpanelrust-backup-{stamp}.tar.gz");

    if dry_run {
        if spec.target_type == "s3" {
            let _ = parse_s3_endpoint(&spec.endpoint)?;
        }
        return Ok(BackupExecOutcome {
            size_bytes: 4096,
            sha256: "0".repeat(64),
            archive_name: archive_name.clone(),
            message: format!("dry-run backup {} -> {}", spec.target_type, archive_name),
        });
    }

    let base_dir = PathBuf::from("/var/backups/cpanelrust");
    fs::create_dir_all(&base_dir)
        .map_err(|e| format!("mkdir /var/backups/cpanelrust gagal: {e}"))?;
    let tmp_dir = base_dir.join(format!("tmp-{stamp}"));
    let dbs_dir = tmp_dir.join("dbs");
    fs::create_dir_all(&dbs_dir).map_err(|e| format!("mkdir tmp dbs gagal: {e}"))?;

    // 1. Dump MariaDB databases
    let mut dumped_mdb = 0usize;
    for db in &spec.mariadb_dbs {
        if !safe_db_ident(db) {
            continue;
        }
        let out = Command::new("mysqldump")
            .args(["--single-transaction", "--quick", "--routines", db])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let _ = fs::write(dbs_dir.join(format!("mariadb-{db}.sql")), &o.stdout);
                dumped_mdb += 1;
            }
        }
    }

    // 2. Dump PostgreSQL databases
    let mut dumped_pg = 0usize;
    for db in &spec.postgres_dbs {
        if !safe_db_ident(db) {
            continue;
        }
        let out = Command::new("runuser")
            .args(["-u", "postgres", "--", "pg_dump", db])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let _ = fs::write(dbs_dir.join(format!("postgres-{db}.sql")), &o.stdout);
                dumped_pg += 1;
            }
        }
    }

    // 3. Kompres /var/www (jika ada) + tmp/dbs ke .tar.gz
    let dest_dir = if spec.target_type == "local"
        && spec.endpoint.starts_with("/var/backups/")
        && !spec.endpoint.contains("..")
    {
        let p = PathBuf::from(&spec.endpoint);
        let _ = fs::create_dir_all(&p);
        p
    } else {
        base_dir.clone()
    };
    let archive_path = dest_dir.join(&archive_name);

    let mut tar_cmd = Command::new("tar");
    tar_cmd.args([
        "--ignore-failed-read",
        "--exclude=*/node_modules",
        "--exclude=*/.next/cache",
        "-czf",
        archive_path.to_string_lossy().as_ref(),
        "-C",
        tmp_dir.to_string_lossy().as_ref(),
        "dbs",
    ]);
    if Path::new("/var/www").is_dir() {
        tar_cmd.args(["-C", "/var/www", "."]);
    }
    let tar_out = tar_cmd.output().map_err(|e| format!("tar gagal: {e}"))?;
    let _ = fs::remove_dir_all(&tmp_dir);
    if !tar_out.status.success() {
        let _ = fs::remove_file(&archive_path);
        return Err(format!(
            "tar arsip gagal: {}",
            String::from_utf8_lossy(&tar_out.stderr).trim()
        ));
    }

    let size_bytes = fs::metadata(&archive_path)
        .map_err(|e| format!("stat arsip gagal: {e}"))?
        .len();
    let sha256 = sha256_file(&archive_path)?;

    // 4. Upload sesuai target_type
    if spec.target_type == "s3" {
        if spec.access_key_id.trim().is_empty() || spec.secret_access_key.trim().is_empty() {
            let _ = fs::remove_file(&archive_path);
            return Err("Access Key ID dan Secret Access Key wajib diisi untuk S3/R2".into());
        }
        let (s3_endpoint, bucket_path) = parse_s3_endpoint(&spec.endpoint)?;
        let remote_dest = format!("r2:{bucket_path}/{archive_name}");
        let up = Command::new("rclone")
            .args([
                "copyto",
                archive_path.to_string_lossy().as_ref(),
                &remote_dest,
            ])
            .env("RCLONE_CONFIG_R2_TYPE", "s3")
            .env("RCLONE_CONFIG_R2_PROVIDER", "Cloudflare")
            .env("RCLONE_CONFIG_R2_ACCESS_KEY_ID", spec.access_key_id.trim())
            .env(
                "RCLONE_CONFIG_R2_SECRET_ACCESS_KEY",
                spec.secret_access_key.trim(),
            )
            .env("RCLONE_CONFIG_R2_ENDPOINT", &s3_endpoint)
            .env("RCLONE_CONFIG_R2_ACL", "private")
            .env("RCLONE_CONFIG_R2_NO_CHECK_BUCKET", "true")
            .output()
            .map_err(|e| format!("rclone gagal dijalankan (sudah terpasang?): {e}"))?;

        let _ = fs::remove_file(&archive_path);
        if !up.status.success() {
            return Err(format!(
                "upload Cloudflare R2 gagal: {}",
                String::from_utf8_lossy(&up.stderr).trim()
            ));
        }

        // Auto-delete backup lama di R2 setelah upload baru sukses (Keep Last N)
        let mut pruned = 0usize;
        if spec.retention_days > 0 {
            let keep = spec.retention_days.max(1) as usize;
            if let Ok(ls) = Command::new("rclone")
                .args([
                    "lsf",
                    &format!("r2:{bucket_path}"),
                    "--files-only",
                    "--include",
                    "cpanelrust-backup-*.tar.gz",
                ])
                .env("RCLONE_CONFIG_R2_TYPE", "s3")
                .env("RCLONE_CONFIG_R2_PROVIDER", "Cloudflare")
                .env("RCLONE_CONFIG_R2_ACCESS_KEY_ID", spec.access_key_id.trim())
                .env(
                    "RCLONE_CONFIG_R2_SECRET_ACCESS_KEY",
                    spec.secret_access_key.trim(),
                )
                .env("RCLONE_CONFIG_R2_ENDPOINT", &s3_endpoint)
                .env("RCLONE_CONFIG_R2_ACL", "private")
                .env("RCLONE_CONFIG_R2_NO_CHECK_BUCKET", "true")
                .output()
            {
                if ls.status.success() {
                    let names: Vec<String> = String::from_utf8_lossy(&ls.stdout)
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect();
                    for old in select_old_backups(names, keep) {
                        if old == archive_name {
                            continue;
                        }
                        if let Ok(del) = Command::new("rclone")
                            .args(["deletefile", &format!("r2:{bucket_path}/{old}")])
                            .env("RCLONE_CONFIG_R2_TYPE", "s3")
                            .env("RCLONE_CONFIG_R2_PROVIDER", "Cloudflare")
                            .env("RCLONE_CONFIG_R2_ACCESS_KEY_ID", spec.access_key_id.trim())
                            .env(
                                "RCLONE_CONFIG_R2_SECRET_ACCESS_KEY",
                                spec.secret_access_key.trim(),
                            )
                            .env("RCLONE_CONFIG_R2_ENDPOINT", &s3_endpoint)
                            .env("RCLONE_CONFIG_R2_ACL", "private")
                            .env("RCLONE_CONFIG_R2_NO_CHECK_BUCKET", "true")
                            .output()
                        {
                            if del.status.success() {
                                pruned += 1;
                            }
                        }
                    }
                }
            }
        }

        let prune_note = if pruned > 0 {
            format!(" · pruned {pruned} old")
        } else {
            String::new()
        };
        return Ok(BackupExecOutcome {
            size_bytes,
            sha256,
            archive_name: archive_name.clone(),
            message: format!(
                "Uploaded to R2 ({bucket_path}/{archive_name}) · {dumped_mdb} MariaDB, {dumped_pg} PostgreSQL{prune_note}"
            ),
        });
    }

    // Auto-delete backup lama lokal setelah arsip baru sukses (Keep Last N)
    let mut pruned = 0usize;
    if spec.retention_days > 0 {
        let keep = spec.retention_days.max(1) as usize;
        if let Ok(entries) = fs::read_dir(&dest_dir) {
            let names: Vec<String> = entries
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            for old in select_old_backups(names, keep) {
                if old == archive_name {
                    continue;
                }
                if fs::remove_file(dest_dir.join(&old)).is_ok() {
                    pruned += 1;
                }
            }
        }
    }

    let prune_note = if pruned > 0 {
        format!(" · pruned {pruned} old")
    } else {
        String::new()
    };
    Ok(BackupExecOutcome {
        size_bytes,
        sha256,
        archive_name: archive_name.clone(),
        message: format!(
            "Saved locally ({}) · {dumped_mdb} MariaDB, {dumped_pg} PostgreSQL{prune_note}",
            archive_path.display()
        ),
    })
}

pub struct BackupRestoreSpec {
    pub target_type: String,
    pub endpoint: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub archive_name: String,
    pub expected_sha256: String,
}

pub fn is_valid_archive_name(name: &str) -> bool {
    name.starts_with("cpanelrust-backup-")
        && name.ends_with(".tar.gz")
        && name.len() <= 96
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

pub fn restore_backup(dry_run: bool, spec: &BackupRestoreSpec) -> Result<String, String> {
    let archive_name = spec.archive_name.trim();
    if !is_valid_archive_name(archive_name) {
        return Err("nama arsip backup tidak valid".into());
    }
    if dry_run {
        if spec.target_type == "s3" {
            let _ = parse_s3_endpoint(&spec.endpoint)?;
        }
        return Ok(format!(
            "dry-run restore {} <- {}",
            spec.target_type, archive_name
        ));
    }

    let base_dir = PathBuf::from("/var/backups/cpanelrust");
    fs::create_dir_all(&base_dir).map_err(|e| format!("mkdir backup dir gagal: {e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();

    let (archive_path, remove_after) = if spec.target_type == "s3" {
        if spec.access_key_id.trim().is_empty() || spec.secret_access_key.trim().is_empty() {
            return Err(
                "Access Key ID dan Secret Access Key wajib diisi untuk restore S3/R2".into(),
            );
        }
        let (s3_endpoint, bucket_path) = parse_s3_endpoint(&spec.endpoint)?;
        let remote_src = format!("r2:{bucket_path}/{archive_name}");
        let local_tmp = base_dir.join(format!("restore-{stamp}.tar.gz"));
        let dl = Command::new("rclone")
            .args(["copyto", &remote_src, local_tmp.to_string_lossy().as_ref()])
            .env("RCLONE_CONFIG_R2_TYPE", "s3")
            .env("RCLONE_CONFIG_R2_PROVIDER", "Cloudflare")
            .env("RCLONE_CONFIG_R2_ACCESS_KEY_ID", spec.access_key_id.trim())
            .env(
                "RCLONE_CONFIG_R2_SECRET_ACCESS_KEY",
                spec.secret_access_key.trim(),
            )
            .env("RCLONE_CONFIG_R2_ENDPOINT", &s3_endpoint)
            .env("RCLONE_CONFIG_R2_ACL", "private")
            .env("RCLONE_CONFIG_R2_NO_CHECK_BUCKET", "true")
            .output()
            .map_err(|e| format!("rclone download gagal: {e}"))?;
        if !dl.status.success() {
            let _ = fs::remove_file(&local_tmp);
            return Err(format!(
                "download arsip dari R2 gagal: {}",
                String::from_utf8_lossy(&dl.stderr).trim()
            ));
        }
        (local_tmp, true)
    } else if spec.target_type == "local" {
        let dir = if spec.endpoint.starts_with("/var/backups/") && !spec.endpoint.contains("..") {
            PathBuf::from(&spec.endpoint)
        } else {
            base_dir.clone()
        };
        let p = dir.join(archive_name);
        if !p.is_file() {
            return Err(format!("file arsip lokal tidak ditemukan: {}", p.display()));
        }
        (p, false)
    } else {
        return Err(format!(
            "restore belum didukung untuk target {}",
            spec.target_type
        ));
    };

    // Verifikasi integritas SHA-256 sebelum mengekstrak apa pun
    let expected = spec.expected_sha256.trim();
    if expected.len() == 64 {
        let actual = sha256_file(&archive_path)?;
        if !actual.eq_ignore_ascii_case(expected) {
            if remove_after {
                let _ = fs::remove_file(&archive_path);
            }
            return Err(format!(
                "SHA-256 mismatch: arsip korup (expected {}, actual {})",
                &expected[..12],
                &actual[..12]
            ));
        }
    }

    let tmp_dir = base_dir.join(format!("restore-tmp-{stamp}"));
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("mkdir restore tmp gagal: {e}"))?;

    let mut errors: Vec<String> = Vec::new();
    let mut details: Vec<String> = Vec::new();
    let short = |b: &[u8]| -> String {
        let t = String::from_utf8_lossy(b);
        let t = t.trim();
        t.chars().take(300).collect::<String>()
    };

    // 1. Ekstrak folder dbs/ lalu restore MariaDB + PostgreSQL (setiap kegagalan dilaporkan)
    match Command::new("tar")
        .args([
            "-xzf",
            archive_path.to_string_lossy().as_ref(),
            "-C",
            tmp_dir.to_string_lossy().as_ref(),
            "dbs",
        ])
        .output()
    {
        Ok(o) if o.status.success() => {}
        Ok(o) => errors.push(format!("ekstrak dbs/ gagal: {}", short(&o.stderr))),
        Err(e) => errors.push(format!("tar tidak bisa dijalankan: {e}")),
    }

    let mut restored_mdb = 0usize;
    let mut restored_pg = 0usize;
    let dbs_dir = tmp_dir.join("dbs");
    if let Ok(entries) = fs::read_dir(&dbs_dir) {
        let mut files: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok().map(|n| (n, e.path())))
            .collect();
        files.sort();
        for (fname, path) in files {
            if let Some(db) = fname
                .strip_prefix("mariadb-")
                .and_then(|s| s.strip_suffix(".sql"))
            {
                if !safe_db_ident(db) {
                    errors.push(format!("nama database MariaDB tidak valid: {db}"));
                    continue;
                }
                let create = format!("CREATE DATABASE IF NOT EXISTS `{db}`");
                match Command::new("mysql").args(["-e", &create]).output() {
                    Ok(o) if o.status.success() => {}
                    Ok(o) => {
                        errors.push(format!(
                            "MariaDB {db}: buat database gagal: {}",
                            short(&o.stderr)
                        ));
                        continue;
                    }
                    Err(e) => {
                        errors.push(format!("MariaDB {db}: mysql tidak bisa dijalankan: {e}"));
                        continue;
                    }
                }
                let file = match fs::File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        errors.push(format!("MariaDB {db}: buka dump gagal: {e}"));
                        continue;
                    }
                };
                match Command::new("mysql")
                    .arg(db)
                    .stdin(Stdio::from(file))
                    .output()
                {
                    Ok(o) if o.status.success() => {
                        restored_mdb += 1;
                        details.push(format!("MariaDB {db} OK"));
                    }
                    Ok(o) => {
                        errors.push(format!("MariaDB {db}: restore gagal: {}", short(&o.stderr)))
                    }
                    Err(e) => {
                        errors.push(format!("MariaDB {db}: mysql tidak bisa dijalankan: {e}"))
                    }
                }
            } else if let Some(db) = fname
                .strip_prefix("postgres-")
                .and_then(|s| s.strip_suffix(".sql"))
            {
                if !safe_db_ident(db) {
                    errors.push(format!("nama database PostgreSQL tidak valid: {db}"));
                    continue;
                }
                let exists = Command::new("runuser")
                    .args([
                        "-u",
                        "postgres",
                        "--",
                        "psql",
                        "-tAc",
                        &format!("SELECT 1 FROM pg_database WHERE datname='{db}'"),
                    ])
                    .output();
                let present = matches!(&exists, Ok(o) if o.status.success()
                    && String::from_utf8_lossy(&o.stdout).trim() == "1");
                if !present {
                    match Command::new("runuser")
                        .args(["-u", "postgres", "--", "createdb", db])
                        .output()
                    {
                        Ok(o) if o.status.success() => {}
                        Ok(o) => {
                            errors.push(format!(
                                "PostgreSQL {db}: buat database gagal: {}",
                                short(&o.stderr)
                            ));
                            continue;
                        }
                        Err(e) => {
                            errors.push(format!("PostgreSQL {db}: createdb gagal: {e}"));
                            continue;
                        }
                    }
                }
                match Command::new("runuser")
                    .args([
                        "-u",
                        "postgres",
                        "--",
                        "psql",
                        "-v",
                        "ON_ERROR_STOP=1",
                        "-d",
                        db,
                        "-f",
                        path.to_string_lossy().as_ref(),
                    ])
                    .output()
                {
                    Ok(o) if o.status.success() => {
                        restored_pg += 1;
                        details.push(format!("PostgreSQL {db} OK"));
                    }
                    Ok(o) => errors.push(format!(
                        "PostgreSQL {db}: restore gagal: {}",
                        short(&o.stderr)
                    )),
                    Err(e) => errors.push(format!("PostgreSQL {db}: psql gagal: {e}")),
                }
            }
        }
    } else {
        errors.push("folder dbs/ tidak ditemukan di arsip".into());
    }

    // 2. Ekstrak file web ke /var/www (tanpa folder dbs/)
    let mut web_restored = false;
    if Path::new("/var/www").is_dir() {
        match Command::new("tar")
            .args([
                "--exclude=dbs",
                "--exclude=./dbs",
                "-xzf",
                archive_path.to_string_lossy().as_ref(),
                "-C",
                "/var/www",
            ])
            .output()
        {
            Ok(o) if o.status.success() => web_restored = true,
            Ok(o) => errors.push(format!("restore /var/www gagal: {}", short(&o.stderr))),
            Err(e) => errors.push(format!("tar /var/www tidak bisa dijalankan: {e}")),
        }
    } else {
        errors.push("/var/www tidak ada di server".into());
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    if remove_after {
        let _ = fs::remove_file(&archive_path);
    }

    let summary = format!(
        "{archive_name} · {restored_mdb} MariaDB, {restored_pg} PostgreSQL, /var/www {}",
        if web_restored { "OK" } else { "GAGAL" }
    );
    if !errors.is_empty() {
        return Err(format!("Restore {summary}. Error: {}", errors.join(" | ")));
    }
    Ok(format!("Restored {summary} ({})", details.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cloudflare_r2_endpoint_and_bucket() {
        let (ep, bucket) =
            parse_s3_endpoint("https://abc123.r2.cloudflarestorage.com/cpanelrust-backups/")
                .unwrap();
        assert_eq!(ep, "https://abc123.r2.cloudflarestorage.com");
        assert_eq!(bucket, "cpanelrust-backups");
        assert!(parse_s3_endpoint("http://insecure/bucket").is_err());
        assert!(parse_s3_endpoint("https://abc123.r2.cloudflarestorage.com").is_err());
    }

    #[test]
    fn selects_old_backups_keeping_newest_n() {
        let items = vec![
            "cpanelrust-backup-1700000100.tar.gz".into(),
            "cpanelrust-backup-1700000300.tar.gz".into(),
            "cpanelrust-backup-1700000200.tar.gz".into(),
            "other-file.txt".into(),
        ];
        assert_eq!(
            select_old_backups(items.clone(), 1),
            vec![
                "cpanelrust-backup-1700000200.tar.gz",
                "cpanelrust-backup-1700000100.tar.gz",
            ]
        );
        assert_eq!(
            select_old_backups(items, 2),
            vec!["cpanelrust-backup-1700000100.tar.gz"]
        );
    }

    /// PoC QA live (dijalankan manual di VPS, `--ignored`): memanggil `restore_backup` asli
    /// terhadap arsip uji lokal. Env: QA_ARCHIVE_NAME, QA_ENDPOINT, QA_SHA256, QA_EXPECT=ok|err.
    #[test]
    #[ignore]
    fn live_restore_probe() {
        let spec = BackupRestoreSpec {
            target_type: "local".into(),
            endpoint: std::env::var("QA_ENDPOINT").expect("QA_ENDPOINT"),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            archive_name: std::env::var("QA_ARCHIVE_NAME").expect("QA_ARCHIVE_NAME"),
            expected_sha256: std::env::var("QA_SHA256").expect("QA_SHA256"),
        };
        let res = restore_backup(false, &spec);
        println!("RESTORE_RESULT: {res:?}");
        match std::env::var("QA_EXPECT").as_deref() {
            Ok("err") => assert!(res.is_err()),
            _ => assert!(res.is_ok()),
        }
    }

    #[test]
    fn validates_restore_archive_name() {
        assert!(is_valid_archive_name("cpanelrust-backup-1796631137.tar.gz"));
        assert!(!is_valid_archive_name("../cpanelrust-backup-1.tar.gz"));
        assert!(!is_valid_archive_name("cpanelrust-backup-1/2.tar.gz"));
        assert!(!is_valid_archive_name("evil.tar.gz"));
    }
}
