use std::{env, fs, path::PathBuf};

pub struct Config {
    pub database_url: String,
    pub bind: String,
    pub master_key_file: PathBuf,
    pub agent_socket_path: PathBuf,
    pub run_migrations: bool,
    pub cookie_secure: bool,
    pub allowed_origins: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
        let origins = env::var("PANEL_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".into());
        Ok(Self {
            database_url,
            bind: env::var("PANEL_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            master_key_file: env::var("PANEL_MASTER_KEY_FILE")
                .unwrap_or_else(|_| ".dev/master.key".into())
                .into(),
            agent_socket_path: env::var("AGENT_SOCKET_PATH")
                .unwrap_or_else(|_| ".dev/agentd.sock".into())
                .into(),
            run_migrations: env::var("PANEL_RUN_MIGRATIONS")
                .map(|v| v != "false")
                .unwrap_or(true),
            // Default aman: Secure. Set PANEL_COOKIE_SECURE=false hanya untuk dev http lokal.
            cookie_secure: env::var("PANEL_COOKIE_SECURE")
                .map(|v| v != "false")
                .unwrap_or(true),
            allowed_origins: origins.split(',').map(|s| s.trim().to_string()).collect(),
        })
    }
}

/// Muat master key (32 byte, mode 0600). Dibuat otomatis bila belum ada.
pub fn load_or_create_master_key(path: &PathBuf) -> Result<db::crypto::MasterKey, String> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    if path.exists() {
        let mode = fs::metadata(path)
            .map_err(|e| e.to_string())?
            .permissions()
            .mode()
            & 0o777;
        if mode & 0o077 != 0 {
            return Err(format!(
                "izin master key {mode:o} terlalu longgar (wajib 0600)"
            ));
        }
        let b = fs::read(path).map_err(|e| e.to_string())?;
        return db::crypto::MasterKey::from_bytes(&b).map_err(|e| e.to_string());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let key = db::crypto::MasterKey::generate();
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, key.as_bytes()).map_err(|e| e.to_string())?;
    Ok(key)
}
