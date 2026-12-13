//! Provisioning database nyata (MariaDB/PostgreSQL). Tanpa shell: SQL dikirim via stdin,
//! identifier divalidasi ketat, password tidak pernah masuk argv/log.
use flate2::read::GzDecoder;
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

pub const IMPORT_STAGE_DIR: &str = "/var/lib/cpanelrust/tmp-imports";
pub const MAX_DUMP_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_DUMP_SQL_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Mariadb,
    Postgresql,
}

impl Engine {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "mariadb" => Ok(Self::Mariadb),
            "postgresql" => Ok(Self::Postgresql),
            _ => Err("engine tidak didukung".into()),
        }
    }
}

fn valid_ident(s: &str) -> bool {
    (3..=63).contains(&s.len())
        && !s.starts_with('_')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn valid_password(p: &str) -> bool {
    (12..=128).contains(&p.len()) && !p.chars().any(|c| c == '\0' || c == '\n' || c == '\r')
}

fn sql_quote(p: &str, mysql: bool) -> String {
    let mut o = p.replace('\'', "''");
    if mysql {
        o = o.replace('\\', "\\\\");
    }
    o
}

pub fn provision_sql(
    engine: Engine,
    db: &str,
    user: &str,
    password: &str,
) -> Result<String, String> {
    if !valid_ident(db) || !valid_ident(user) {
        return Err("identifier database/user tidak valid".into());
    }
    if !valid_password(password) {
        return Err("password database tidak valid".into());
    }
    Ok(match engine {
        Engine::Mariadb => {
            let pw = sql_quote(password, true);
            format!(
                "CREATE DATABASE IF NOT EXISTS `{db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;\n\
                 CREATE USER IF NOT EXISTS '{user}'@'localhost' IDENTIFIED BY '{pw}';\n\
                 ALTER USER '{user}'@'localhost' IDENTIFIED BY '{pw}';\n\
                 CREATE USER IF NOT EXISTS '{user}'@'127.0.0.1' IDENTIFIED BY '{pw}';\n\
                 ALTER USER '{user}'@'127.0.0.1' IDENTIFIED BY '{pw}';\n\
                 GRANT ALL PRIVILEGES ON `{db}`.* TO '{user}'@'localhost';\n\
                 GRANT ALL PRIVILEGES ON `{db}`.* TO '{user}'@'127.0.0.1';\n\
                 FLUSH PRIVILEGES;\n"
            )
        }
        Engine::Postgresql => {
            let pw = sql_quote(password, false);
            format!(
                "DO $$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = '{user}') THEN \
                 CREATE ROLE \"{user}\" LOGIN PASSWORD '{pw}'; ELSE ALTER ROLE \"{user}\" PASSWORD '{pw}'; END IF; END $$;\n\
                 SELECT 'CREATE DATABASE \"{db}\" OWNER \"{user}\"' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = '{db}')\\gexec\n\
                 ALTER DATABASE \"{db}\" OWNER TO \"{user}\";\n"
            )
        }
    })
}

pub fn drop_sql(engine: Engine, db: &str, user: &str) -> Result<String, String> {
    if !valid_ident(db) || !valid_ident(user) {
        return Err("identifier database/user tidak valid".into());
    }
    Ok(match engine {
        Engine::Mariadb => format!(
            "DROP DATABASE IF EXISTS `{db}`;\nDROP USER IF EXISTS '{user}'@'localhost';\nDROP USER IF EXISTS '{user}'@'127.0.0.1';\nFLUSH PRIVILEGES;\n"
        ),
        Engine::Postgresql => {
            format!("DROP DATABASE IF EXISTS \"{db}\";\nDROP ROLE IF EXISTS \"{user}\";\n")
        }
    })
}

pub fn run_sql(engine: Engine, sql: &str) -> Result<(), String> {
    let mut cmd = match engine {
        Engine::Mariadb => Command::new("mysql"),
        Engine::Postgresql => {
            let mut c = Command::new("runuser");
            c.args([
                "-u",
                "postgres",
                "--",
                "psql",
                "-v",
                "ON_ERROR_STOP=1",
                "-f",
                "-",
            ]);
            c
        }
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal menjalankan klien database: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("stdin tidak tersedia")?
        .write_all(sql.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[derive(Debug, Clone)]
pub struct DbTableStat {
    pub name: String,
    pub rows: i64,
    pub size_bytes: i64,
    pub engine: String,
}

const MAX_EXPORT_BYTES: usize = 16 * 1024 * 1024;

pub fn inspect_database(
    engine: Engine,
    db: &str,
    dry_run: bool,
) -> Result<(i64, Vec<DbTableStat>), String> {
    if !valid_ident(db) {
        return Err("identifier database tidak valid".into());
    }
    if dry_run {
        return Ok((0, Vec::new()));
    }
    let out = match engine {
        Engine::Mariadb => Command::new("mariadb")
            .args([
                "-N",
                "-B",
                "-e",
                &format!(
                    "SELECT table_name, COALESCE(table_rows,0), COALESCE(data_length+index_length,0), COALESCE(engine,'') \
                     FROM information_schema.tables WHERE table_schema='{db}' \
                     ORDER BY (data_length+index_length) DESC LIMIT 200;"
                ),
            ])
            .output()
            .map_err(|e| format!("gagal menjalankan mariadb: {e}"))?,
        Engine::Postgresql => Command::new("runuser")
            .args([
                "-u",
                "postgres",
                "--",
                "psql",
                "-d",
                db,
                "-t",
                "-A",
                "-F",
                "\t",
                "-c",
                "SELECT relname, COALESCE(n_live_tup,0), pg_total_relation_size(relid), 'postgresql' \
                 FROM pg_stat_user_tables ORDER BY pg_total_relation_size(relid) DESC LIMIT 200;",
            ])
            .output()
            .map_err(|e| format!("gagal menjalankan psql: {e}"))?,
    };
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut tables = Vec::new();
    let mut total: i64 = 0;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        if cols.len() >= 3 {
            let rows = cols[1].parse::<i64>().unwrap_or(0);
            let size = cols[2].parse::<i64>().unwrap_or(0);
            total = total.saturating_add(size);
            tables.push(DbTableStat {
                name: cols[0].to_string(),
                rows,
                size_bytes: size,
                engine: cols.get(3).copied().unwrap_or("").to_string(),
            });
        }
    }
    Ok((total, tables))
}

pub fn optimize_database(engine: Engine, db: &str, dry_run: bool) -> Result<(u32, String), String> {
    if !valid_ident(db) {
        return Err("identifier database tidak valid".into());
    }
    if dry_run {
        return Ok((0, format!("dry-run: database {db} dioptimasi")));
    }
    match engine {
        Engine::Mariadb => {
            let out = Command::new("mariadb-check")
                .args(["--optimize", "--databases", db])
                .output()
                .map_err(|e| format!("gagal menjalankan mariadb-check: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            let count = stdout
                .lines()
                .filter(|l| l.contains(&format!("{db}.")))
                .count() as u32;
            Ok((
                count,
                format!("Optimasi MariaDB selesai ({count} tabel dioptimasi/dianalisis)."),
            ))
        }
        Engine::Postgresql => {
            let (_, tables) = inspect_database(engine, db, false).unwrap_or((0, Vec::new()));
            let out = Command::new("runuser")
                .args([
                    "-u",
                    "postgres",
                    "--",
                    "psql",
                    "-d",
                    db,
                    "-c",
                    "VACUUM ANALYZE;",
                ])
                .output()
                .map_err(|e| format!("gagal menjalankan VACUUM ANALYZE: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            let count = tables.len() as u32;
            Ok((
                count,
                format!("VACUUM ANALYZE PostgreSQL selesai ({count} tabel dioptimasi)."),
            ))
        }
    }
}

pub fn export_database(engine: Engine, db: &str, dry_run: bool) -> Result<String, String> {
    if !valid_ident(db) {
        return Err("identifier database tidak valid".into());
    }
    if dry_run {
        return Ok(format!("-- dry-run SQL dump for {db}\n"));
    }
    let out = match engine {
        Engine::Mariadb => Command::new("mysqldump")
            .args([
                "--single-transaction",
                "--quick",
                "--routines",
                "--triggers",
                db,
            ])
            .output()
            .map_err(|e| format!("gagal menjalankan mysqldump: {e}"))?,
        Engine::Postgresql => Command::new("runuser")
            .args([
                "-u",
                "postgres",
                "--",
                "pg_dump",
                "--no-owner",
                "--no-privileges",
                "--clean",
                "--if-exists",
                db,
            ])
            .output()
            .map_err(|e| format!("gagal menjalankan pg_dump: {e}"))?,
    };
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if out.stdout.len() > MAX_EXPORT_BYTES {
        return Err("ukuran dump melebihi batas 16 MB untuk ekspor HTTP langsung".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Header aman bawaan `pg_dump` PostgreSQL 17/18 (`\restrict <key>` / `\unrestrict <key>`).
fn is_pg18_restrict_header(trimmed: &str) -> bool {
    let key = if let Some(rest) = trimmed.strip_prefix("\\restrict ") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("\\unrestrict ") {
        rest
    } else {
        return false;
    };
    (1..=128).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn starts_copy_from_stdin(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("copy ") && lower.ends_with(" from stdin;")
}

/// Validator stateful per baris untuk dump `psql`:
/// - Mengizinkan `\.` HANYA sebagai penutup blok `COPY ... FROM stdin;`.
/// - Menyaring header aman PG 17/18 (`\restrict` / `\unrestrict`).
/// - Memblokir mutlak seluruh meta-command backslash lain (`\!`, `\c`, `\i`, `\o`, `\copy`, `\gexec`, dll.) & byte NUL.
#[derive(Default)]
pub struct PsqlStreamValidator {
    in_copy_stdin: bool,
}

impl PsqlStreamValidator {
    /// Kembalikan `Ok(true)` jika baris aman diteruskan ke `psql`, `Ok(false)` jika baris header aman harus dilewati.
    pub fn check_line(&mut self, line: &str) -> Result<bool, String> {
        if line.contains('\0') {
            return Err("null byte dilarang di dalam SQL dump".into());
        }
        let trimmed = line.trim();
        if self.in_copy_stdin {
            if trimmed == "\\." {
                self.in_copy_stdin = false;
            }
            return Ok(true);
        }
        let ltrim = line.trim_start();
        if is_pg18_restrict_header(trimmed) {
            return Ok(false);
        }
        if ltrim.starts_with('\\') {
            return Err("meta-command backslash psql dilarang demi keamanan".into());
        }
        if line.contains("\\!") {
            return Err("meta-command shell psql (\\!) dilarang".into());
        }
        if starts_copy_from_stdin(trimmed) {
            self.in_copy_stdin = true;
        }
        Ok(true)
    }
}

/// Blokir seluruh meta-command backslash `psql` berbahaya (`\!`, `\c`, `\i`, `\o`, `\copy`, `\gexec`, dll.)
/// sambil tetap mengizinkan format resmi `pg_dump` (`COPY ... FROM stdin;` + `\.` & `\restrict`/`\unrestrict`).
pub fn reject_psql_meta_commands(sql: &str) -> Result<(), String> {
    let mut v = PsqlStreamValidator::default();
    for line in sql.lines() {
        let _ = v.check_line(line)?;
    }
    Ok(())
}

fn sanitize_psql_script(sql: &str) -> Result<String, String> {
    let mut v = PsqlStreamValidator::default();
    let mut out = String::with_capacity(sql.len());
    for line in sql.split_inclusive('\n') {
        if v.check_line(line)? {
            out.push_str(line);
        }
    }
    Ok(out)
}

#[cfg(target_os = "linux")]
fn drop_to_nobody(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.uid(65534).gid(65534);
}

#[cfg(not(target_os = "linux"))]
fn drop_to_nobody(_cmd: &mut Command) {}

pub fn import_database(
    engine: Engine,
    db: &str,
    db_user: &str,
    db_password: &str,
    sql_script: &str,
    dry_run: bool,
) -> Result<(u64, String), String> {
    if !valid_ident(db) || !valid_ident(db_user) {
        return Err("identifier database/user tidak valid".into());
    }
    if !valid_password(db_password) {
        return Err("kredensial database tidak valid".into());
    }
    let bytes = sql_script.len() as u64;
    if bytes == 0 || bytes > 2 * 1024 * 1024 {
        return Err("ukuran script SQL harus antara 1 B hingga 2 MB".into());
    }
    let effective_sql = if engine == Engine::Postgresql {
        sanitize_psql_script(sql_script)?
    } else {
        if sql_script.contains('\0') {
            return Err("null byte dilarang di dalam SQL".into());
        }
        sql_script.to_string()
    };
    if dry_run {
        return Ok((bytes, format!("dry-run: {bytes} B SQL diimpor ke {db}")));
    }
    let mut cmd = match engine {
        Engine::Mariadb => {
            let mut c = Command::new("mariadb");
            c.args(["--no-defaults", "-h", "127.0.0.1", "-u", db_user, db])
                .env("MYSQL_PWD", db_password);
            drop_to_nobody(&mut c);
            c
        }
        Engine::Postgresql => {
            let mut c = Command::new("psql");
            c.args([
                "-X",
                "-h",
                "127.0.0.1",
                "-U",
                db_user,
                "-v",
                "ON_ERROR_STOP=1",
                "-d",
                db,
                "-f",
                "-",
            ])
            .env("PGPASSWORD", db_password);
            drop_to_nobody(&mut c);
            c
        }
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal menjalankan import DB: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("stdin tidak tersedia")?
        .write_all(effective_sql.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok((bytes, format!("Import SQL ke {db} berhasil ({bytes} B).")))
}

struct StageFileGuard(PathBuf);

impl Drop for StageFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn clean_database_tables(
    engine: Engine,
    db: &str,
    db_user: &str,
    db_password: &str,
) -> Result<(), String> {
    match engine {
        Engine::Postgresql => {
            let mut c = Command::new("psql");
            c.args([
                "-X",
                "-h",
                "127.0.0.1",
                "-U",
                db_user,
                "-v",
                "ON_ERROR_STOP=1",
                "-d",
                db,
                "-c",
                "DROP SCHEMA public CASCADE; CREATE SCHEMA public;",
            ])
            .env("PGPASSWORD", db_password);
            drop_to_nobody(&mut c);
            let out = c
                .output()
                .map_err(|e| format!("gagal membersihkan schema PostgreSQL: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "gagal clean schema PostgreSQL: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(())
        }
        Engine::Mariadb => {
            let list_sql = format!(
                "SELECT TABLE_TYPE, TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db}';"
            );
            let mut q = Command::new("mariadb");
            q.args([
                "--no-defaults",
                "-h",
                "127.0.0.1",
                "-u",
                db_user,
                "--batch",
                "--skip-column-names",
                db,
                "-e",
                &list_sql,
            ])
            .env("MYSQL_PWD", db_password);
            drop_to_nobody(&mut q);
            let out = q
                .output()
                .map_err(|e| format!("gagal membaca daftar tabel MariaDB: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "gagal membaca daftar tabel MariaDB: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            let mut drop_sql = String::from("SET FOREIGN_KEY_CHECKS = 0;\n");
            let mut count = 0usize;
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let mut parts = line.splitn(2, '\t');
                let ttype = parts.next().unwrap_or("").trim();
                let name = parts.next().unwrap_or("").trim();
                if name.is_empty() || name.contains('\0') {
                    continue;
                }
                let escaped = name.replace('`', "``");
                if ttype.eq_ignore_ascii_case("VIEW") {
                    drop_sql.push_str(&format!("DROP VIEW IF EXISTS `{escaped}`;\n"));
                } else {
                    drop_sql.push_str(&format!("DROP TABLE IF EXISTS `{escaped}`;\n"));
                }
                count += 1;
            }
            drop_sql.push_str("SET FOREIGN_KEY_CHECKS = 1;\n");
            if count == 0 {
                return Ok(());
            }
            let mut c = Command::new("mariadb");
            c.args(["--no-defaults", "-h", "127.0.0.1", "-u", db_user, db])
                .env("MYSQL_PWD", db_password);
            drop_to_nobody(&mut c);
            let mut child = c
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("gagal membersihkan tabel MariaDB: {e}"))?;
            child
                .stdin
                .take()
                .ok_or("stdin tidak tersedia")?
                .write_all(drop_sql.as_bytes())
                .map_err(|e| e.to_string())?;
            let res = child.wait_with_output().map_err(|e| e.to_string())?;
            if !res.status.success() {
                return Err(format!(
                    "gagal clean tabel MariaDB: {}",
                    String::from_utf8_lossy(&res.stderr).trim()
                ));
            }
            Ok(())
        }
    }
}

/// Import SQL dump streaming dari file staging (`.sql` atau `.sql.gz`) hingga 50 MB upload / 128 MB SQL.
/// File staging selalu dihapus otomatis (RAII guard) setelah selesai atau gagal.
#[allow(clippy::too_many_arguments)]
pub fn import_database_dump(
    engine: Engine,
    db: &str,
    db_user: &str,
    db_password: &str,
    staged_path: &str,
    stage_root: &Path,
    clean_before_import: bool,
    dry_run: bool,
) -> Result<(u64, bool, String), String> {
    if !valid_ident(db) || !valid_ident(db_user) {
        return Err("identifier database/user tidak valid".into());
    }
    if !valid_password(db_password) {
        return Err("kredensial database tidak valid".into());
    }
    let raw_path = Path::new(staged_path);
    let sym_meta = fs::symlink_metadata(raw_path)
        .map_err(|_| "file staging dump tidak ditemukan".to_string())?;
    if sym_meta.file_type().is_symlink() || !sym_meta.file_type().is_file() {
        return Err("file staging harus berupa file reguler (bukan symlink)".into());
    }
    let canon_root =
        fs::canonicalize(stage_root).map_err(|_| "direktori staging tidak valid".to_string())?;
    let canon_file =
        fs::canonicalize(raw_path).map_err(|_| "path staging tidak valid".to_string())?;
    if !canon_file.starts_with(&canon_root) || canon_file == canon_root {
        return Err("path staging berada di luar direktori yang diizinkan".into());
    }
    let _cleanup = StageFileGuard(canon_file.clone());

    let file_len = sym_meta.len();
    if file_len == 0 || file_len > MAX_DUMP_UPLOAD_BYTES {
        return Err("ukuran file dump harus antara 1 B hingga 50 MB".into());
    }

    let mut magic = [0u8; 2];
    {
        let mut f = File::open(&canon_file).map_err(|e| format!("gagal membuka dump: {e}"))?;
        let n = f
            .read(&mut magic)
            .map_err(|e| format!("gagal membaca header dump: {e}"))?;
        if n == 0 {
            return Err("file dump kosong".into());
        }
    }
    let is_gzip = magic == [0x1f, 0x8b];
    let file = File::open(&canon_file).map_err(|e| format!("gagal membuka dump: {e}"))?;
    let mut reader: Box<dyn BufRead> = if is_gzip {
        Box::new(BufReader::with_capacity(64 * 1024, GzDecoder::new(file)))
    } else {
        Box::new(BufReader::with_capacity(64 * 1024, file))
    };

    let mut validator = PsqlStreamValidator::default();
    let mut sql_bytes: u64 = 0;
    let mut buf = Vec::with_capacity(8192);

    if dry_run {
        loop {
            buf.clear();
            let n = reader
                .read_until(b'\n', &mut buf)
                .map_err(|e| format!("gagal membaca/dekompresi dump: {e}"))?;
            if n == 0 {
                break;
            }
            sql_bytes = sql_bytes.saturating_add(n as u64);
            if sql_bytes > MAX_DUMP_SQL_BYTES {
                return Err(
                    "ukuran SQL hasil dekompresi melebihi batas 128 MB (gzip bomb guard)".into(),
                );
            }
            if buf.contains(&0) {
                return Err("null byte dilarang di dalam SQL dump".into());
            }
            if engine == Engine::Postgresql {
                let line = String::from_utf8_lossy(&buf);
                let _ = validator.check_line(&line)?;
            }
        }
        if sql_bytes == 0 {
            return Err("isi SQL dump kosong".into());
        }
        return Ok((
            sql_bytes,
            is_gzip,
            format!("dry-run: {sql_bytes} B SQL dump valid untuk {db}"),
        ));
    }

    if clean_before_import {
        clean_database_tables(engine, db, db_user, db_password)?;
    }

    let mut cmd = match engine {
        Engine::Mariadb => {
            let mut c = Command::new("mariadb");
            c.args(["--no-defaults", "-h", "127.0.0.1", "-u", db_user, db])
                .env("MYSQL_PWD", db_password);
            drop_to_nobody(&mut c);
            c
        }
        Engine::Postgresql => {
            let mut c = Command::new("psql");
            c.args([
                "-X",
                "-h",
                "127.0.0.1",
                "-U",
                db_user,
                "-v",
                "ON_ERROR_STOP=1",
                "-d",
                db,
                "-f",
                "-",
            ])
            .env("PGPASSWORD", db_password);
            drop_to_nobody(&mut c);
            c
        }
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal menjalankan import dump DB: {e}"))?;

    let stream_res: Result<(), String> = (|| {
        let mut stdin = child.stdin.take().ok_or("stdin tidak tersedia")?;
        loop {
            buf.clear();
            let n = reader
                .read_until(b'\n', &mut buf)
                .map_err(|e| format!("gagal membaca/dekompresi dump: {e}"))?;
            if n == 0 {
                break;
            }
            sql_bytes = sql_bytes.saturating_add(n as u64);
            if sql_bytes > MAX_DUMP_SQL_BYTES {
                return Err(
                    "ukuran SQL hasil dekompresi melebihi batas 128 MB (gzip bomb guard)".into(),
                );
            }
            if buf.contains(&0) {
                return Err("null byte dilarang di dalam SQL dump".into());
            }
            if engine == Engine::Postgresql {
                let line = String::from_utf8_lossy(&buf);
                if !validator.check_line(&line)? {
                    continue;
                }
            }
            if let Err(e) = stdin.write_all(&buf) {
                // Jika psql/mariadb berhenti lebih awal karena SQL error, lanjut baca stderr
                if e.kind() == std::io::ErrorKind::BrokenPipe {
                    break;
                }
                return Err(format!("gagal mengirim SQL ke proses DB: {e}"));
            }
        }
        stdin
            .flush()
            .map_err(|e| format!("gagal flush stream SQL: {e}"))?;
        Ok(())
    })();

    if let Err(err) = stream_res {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("gagal menunggu proses import DB: {e}"))?;
    if !out.status.success() {
        let stderr_raw = String::from_utf8_lossy(&out.stderr);
        let msg = stderr_raw.trim();
        let snippet: String = msg.chars().take(500).collect();
        return Err(if snippet.is_empty() {
            "import SQL gagal dengan exit code non-zero".into()
        } else {
            snippet
        });
    }
    if sql_bytes == 0 {
        return Err("isi SQL dump kosong".into());
    }
    let fmt_note = if is_gzip { ", gzip" } else { "" };
    Ok((
        sql_bytes,
        is_gzip,
        format!("Import SQL dump ke {db} berhasil ({sql_bytes} B SQL{fmt_note})."),
    ))
}

pub fn change_password_sql(
    engine: Engine,
    user: &str,
    new_password: &str,
) -> Result<String, String> {
    if !valid_ident(user) {
        return Err("identifier user database tidak valid".into());
    }
    if !valid_password(new_password) {
        return Err("password database minimal 12 karakter".into());
    }
    Ok(match engine {
        Engine::Mariadb => {
            let pw = sql_quote(new_password, true);
            format!(
                "ALTER USER IF EXISTS '{user}'@'localhost' IDENTIFIED BY '{pw}';\n\
                 ALTER USER IF EXISTS '{user}'@'127.0.0.1' IDENTIFIED BY '{pw}';\n\
                 FLUSH PRIVILEGES;\n"
            )
        }
        Engine::Postgresql => {
            let pw = sql_quote(new_password, false);
            format!("ALTER ROLE \"{user}\" WITH PASSWORD '{pw}';\n")
        }
    })
}

pub fn change_database_password(
    engine: Engine,
    user: &str,
    new_password: &str,
    dry_run: bool,
) -> Result<String, String> {
    let sql = change_password_sql(engine, user, new_password)?;
    if dry_run {
        return Ok(format!("dry-run: password user {user} diperbarui"));
    }
    run_sql(engine, &sql)?;
    Ok(format!(
        "Password user database {user} berhasil diperbarui."
    ))
}

#[derive(Debug, Clone)]
pub struct DbQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
    pub elapsed_ms: u64,
    pub message: String,
}

const MAX_QUERY_OUTPUT_BYTES: usize = 512 * 1024;
const MAX_CELL_CHARS: usize = 500;

fn parse_tsv_result(raw: &str, limit: usize, elapsed_ms: u64) -> DbQueryResult {
    let mut lines = raw.lines().filter(|l| !l.is_empty());
    let Some(header_line) = lines.next() else {
        return DbQueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            truncated: false,
            elapsed_ms,
            message: "Query berhasil dieksekusi.".into(),
        };
    };
    let columns: Vec<String> = header_line.split('\t').map(|s| s.to_string()).collect();
    let mut rows = Vec::new();
    let mut truncated = false;
    for line in lines {
        if rows.len() >= limit {
            truncated = true;
            break;
        }
        let vals: Vec<String> = line
            .split('\t')
            .map(|c| {
                if c.chars().count() > MAX_CELL_CHARS {
                    let s: String = c.chars().take(MAX_CELL_CHARS).collect();
                    format!("{s}...")
                } else {
                    c.to_string()
                }
            })
            .collect();
        rows.push(vals);
    }
    let msg = if truncated {
        format!("Menampilkan {} baris pertama (dibatasi).", rows.len())
    } else {
        format!("{} baris ditemukan.", rows.len())
    };
    DbQueryResult {
        columns,
        rows,
        truncated,
        elapsed_ms,
        message: msg,
    }
}

pub fn query_database(
    engine: Engine,
    db: &str,
    db_user: &str,
    db_password: &str,
    sql: &str,
    max_rows: u32,
    dry_run: bool,
) -> Result<DbQueryResult, String> {
    if !valid_ident(db) || !valid_ident(db_user) {
        return Err("identifier database/user tidak valid".into());
    }
    if !valid_password(db_password) {
        return Err("kredensial database tidak valid".into());
    }
    let trimmed = sql.trim();
    if trimmed.is_empty() || trimmed.len() > 32 * 1024 || trimmed.contains('\0') {
        return Err("query SQL tidak valid (maks 32 KB)".into());
    }
    if engine == Engine::Postgresql {
        reject_psql_meta_commands(trimmed)?;
    }
    let limit = max_rows.clamp(1, 100) as usize;
    if dry_run {
        return Ok(DbQueryResult {
            columns: vec!["status".into()],
            rows: vec![vec!["dry-run ok".into()]],
            truncated: false,
            elapsed_ms: 1,
            message: "dry-run ok".into(),
        });
    }

    let started = Instant::now();
    let (mut cmd, full_sql) = match engine {
        Engine::Mariadb => {
            let mut c = Command::new("mariadb");
            c.args([
                "--no-defaults",
                "-h",
                "127.0.0.1",
                "-u",
                db_user,
                "--batch",
                db,
            ])
            .env("MYSQL_PWD", db_password);
            drop_to_nobody(&mut c);
            (
                c,
                format!("SET SESSION max_statement_time=15;\n{trimmed}\n"),
            )
        }
        Engine::Postgresql => {
            let mut c = Command::new("psql");
            c.args([
                "-X",
                "-h",
                "127.0.0.1",
                "-U",
                db_user,
                "-q",
                "-v",
                "ON_ERROR_STOP=1",
                "-A",
                "-F",
                "\t",
                "-P",
                "footer=off",
                "-d",
                db,
                "-f",
                "-",
            ])
            .env("PGPASSWORD", db_password);
            drop_to_nobody(&mut c);
            (c, format!("SET statement_timeout = '15s';\n{trimmed}\n"))
        }
    };

    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gagal menjalankan query DB: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("stdin tidak tersedia")?
        .write_all(full_sql.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let slice = if out.stdout.len() > MAX_QUERY_OUTPUT_BYTES {
        &out.stdout[..MAX_QUERY_OUTPUT_BYTES]
    } else {
        &out.stdout[..]
    };
    let text = String::from_utf8_lossy(slice);
    Ok(parse_tsv_result(&text, limit, elapsed_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_injection_identifiers_and_weak_password() {
        assert!(provision_sql(
            Engine::Mariadb,
            "a`; DROP",
            "user_ok",
            "passw0rd-long-enough"
        )
        .is_err());
        assert!(provision_sql(Engine::Mariadb, "db_ok", "u'x", "passw0rd-long-enough").is_err());
        assert!(provision_sql(Engine::Postgresql, "db_ok", "user_ok", "short").is_err());
        assert!(drop_sql(Engine::Mariadb, "Bad-Name", "user_ok").is_err());
    }

    #[test]
    fn rejects_psql_meta_commands_and_requires_tenant_credentials() {
        assert!(reject_psql_meta_commands("\\! id").is_err());
        assert!(reject_psql_meta_commands("SELECT 1;\n  \\c rustpanel").is_err());
        assert!(reject_psql_meta_commands("SELECT 1; \\! cat /etc/passwd").is_err());
        assert!(reject_psql_meta_commands("SELECT * FROM wp_posts LIMIT 10;").is_ok());

        assert!(query_database(
            Engine::Postgresql,
            "app_db",
            "",
            "Passw0rd-Valid-1234",
            "SELECT 1;",
            10,
            true
        )
        .is_err());
        assert!(import_database(
            Engine::Postgresql,
            "app_db",
            "u_app",
            "Passw0rd-Valid-1234",
            "\\! id",
            true
        )
        .is_err());
        assert!(query_database(
            Engine::Postgresql,
            "app_db",
            "u_app",
            "Passw0rd-Valid-1234",
            "SELECT 1;",
            10,
            true
        )
        .is_ok());
    }

    #[test]
    fn pg18_dump_with_restrict_and_copy_stdin_is_accepted_while_shell_meta_rejected() {
        let valid_pg18 = "\\restrict 9aB3kL0xYz\n\
            SET statement_timeout = 0;\n\
            CREATE TABLE public.users (id int, name text);\n\
            COPY public.users (id, name) FROM stdin;\n\
            1\talice\n\
            2\t\\\\hello\n\
            \\.\n\
            \\unrestrict 9aB3kL0xYz\n";
        assert!(reject_psql_meta_commands(valid_pg18).is_ok());
        let cleaned = sanitize_psql_script(valid_pg18).unwrap();
        assert!(!cleaned.contains("\\restrict"));
        assert!(!cleaned.contains("\\unrestrict"));
        assert!(cleaned.contains("COPY public.users (id, name) FROM stdin;"));
        assert!(cleaned.contains("\\.\n"));

        // Meta-command berbahaya & \. di luar COPY harus tetap ditolak
        assert!(reject_psql_meta_commands("\\restrict abc; \\! id").is_err());
        assert!(reject_psql_meta_commands("\\i /etc/passwd").is_err());
        assert!(reject_psql_meta_commands("\\copy users FROM '/etc/passwd'").is_err());
        assert!(reject_psql_meta_commands("\\.\nSELECT 1;").is_err());
        assert!(reject_psql_meta_commands("SELECT 1;\n\\gexec").is_err());
    }

    #[test]
    fn import_database_dump_handles_plain_and_gzip_and_cleans_staged_file() {
        use flate2::{write::GzEncoder, Compression};
        let dir =
            std::env::temp_dir().join(format!("cpanelrust-dbdump-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let sql = "\\restrict Abc123\nCREATE TABLE t1 (id int);\nCOPY t1 (id) FROM stdin;\n1\n\\.\n\\unrestrict Abc123\n";
        let plain_path = dir.join("plain.sql");
        fs::write(&plain_path, sql).unwrap();
        let (bytes, gz, _) = import_database_dump(
            Engine::Postgresql,
            "app_db",
            "u_app",
            "Passw0rd-Valid-1234",
            plain_path.to_str().unwrap(),
            &dir,
            false,
            true,
        )
        .unwrap();
        assert!(!gz);
        assert_eq!(bytes, sql.len() as u64);
        assert!(!plain_path.exists(), "staged plain file must be deleted");

        let gz_path = dir.join("dump.sql.gz");
        {
            let f = File::create(&gz_path).unwrap();
            let mut enc = GzEncoder::new(f, Compression::default());
            enc.write_all(sql.as_bytes()).unwrap();
            enc.finish().unwrap();
        }
        let (bytes_gz, is_gz, _) = import_database_dump(
            Engine::Postgresql,
            "app_db",
            "u_app",
            "Passw0rd-Valid-1234",
            gz_path.to_str().unwrap(),
            &dir,
            false,
            true,
        )
        .unwrap();
        assert!(is_gz);
        assert_eq!(bytes_gz, sql.len() as u64);
        assert!(!gz_path.exists(), "staged gz file must be deleted");

        // Path traversal di luar stage_root harus ditolak
        let outside = std::env::temp_dir().join(format!("outside-{}.sql", std::process::id()));
        fs::write(&outside, "SELECT 1;\n").unwrap();
        assert!(import_database_dump(
            Engine::Postgresql,
            "app_db",
            "u_app",
            "Passw0rd-Valid-1234",
            outside.to_str().unwrap(),
            &dir,
            false,
            true,
        )
        .is_err());
        let _ = fs::remove_file(&outside);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn escapes_quotes_in_password() {
        let s = provision_sql(Engine::Mariadb, "db_ok", "user_ok", "pa'ss\\word-1234").unwrap();
        assert!(s.contains("pa''ss\\\\word-1234"));
        let p = provision_sql(Engine::Postgresql, "db_ok", "user_ok", "pa'ss-word-1234").unwrap();
        assert!(p.contains("pa''ss-word-1234"));
    }

    /// Dipakai CI untuk memverifikasi SQL terhadap server DB nyata.
    #[test]
    #[ignore]
    fn dump_sql() {
        let m =
            provision_sql(Engine::Mariadb, "ci_db_test", "ci_user", "Passw0rd-CI-1234").unwrap();
        let p = provision_sql(
            Engine::Postgresql,
            "ci_db_test",
            "ci_user",
            "Passw0rd-CI-1234",
        )
        .unwrap();
        println!("--MARIADB--\n{m}--END--\n--PG--\n{p}--END--");
    }
}
