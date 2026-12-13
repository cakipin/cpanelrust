//! Provisioning database nyata (MariaDB/PostgreSQL). Tanpa shell: SQL dikirim via stdin,
//! identifier divalidasi ketat, password tidak pernah masuk argv/log.
use std::{
    io::Write,
    process::{Command, Stdio},
    time::Instant,
};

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

/// Blokir seluruh meta-command backslash `psql` (`\!`, `\c`, `\i`, `\o`, `\copy`, `\gexec`, dll.)
/// agar klien `psql` tidak pernah mengeksekusi perintah shell atau berpindah database.
pub fn reject_psql_meta_commands(sql: &str) -> Result<(), String> {
    if sql.contains("\\!") {
        return Err("meta-command shell psql (\\!) dilarang".into());
    }
    for line in sql.lines() {
        let t = line.trim_start();
        if t.starts_with('\\') {
            return Err("meta-command backslash psql dilarang demi keamanan".into());
        }
    }
    Ok(())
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
    if engine == Engine::Postgresql {
        reject_psql_meta_commands(sql_script)?;
    }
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
        .write_all(sql_script.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok((bytes, format!("Import SQL ke {db} berhasil ({bytes} B).")))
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
