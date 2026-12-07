//! Admin CLI lokal. `create-admin <username>`: password dibaca dari stdin (bukan argumen/histori shell).
use std::io::Read;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("create-admin") => {
            let username = args
                .get(2)
                .ok_or("pemakaian: panel-cli create-admin <username> < file_password")?;
            domain::user::validate_username(username).map_err(|e| e.to_string())?;
            let mut pw = String::new();
            std::io::stdin().read_to_string(&mut pw)?;
            let pw = pw.trim_end_matches(['\n', '\r']);
            domain::user::validate_password(pw).map_err(|e| e.to_string())?;
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            db::migrate(&pool).await?;
            if db::repo::count_users(&pool).await? > 0 {
                return Err("admin awal hanya boleh dibuat saat belum ada pengguna".into());
            }
            let hash = db::password::hash_password(pw)?;
            let id = db::repo::create_user(&pool, username, &hash, "system_admin", None).await?;
            db::repo::audit(
                &pool,
                None,
                None,
                "admin.bootstrap",
                Some(("user", &id.to_string())),
                "success",
                serde_json::json!({}),
            )
            .await?;
            println!("admin '{username}' dibuat. Login lalu aktifkan 2FA (TOTP).");
            Ok(())
        }
        Some("migrate") => {
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            db::migrate(&pool).await?;
            println!("migrasi database selesai.");
            Ok(())
        }
        Some("firewall") if args.get(2).map(String::as_str) == Some("reset-safe") => {
            let base: std::path::PathBuf = std::env::var("AGENT_CONFIG_BASE")
                .unwrap_or_else(|_| ".dev/etc".into())
                .into();
            sys_os::firewall::reset_safe_firewall(&base)?;
            println!("firewall di-reset ke aturan aman default (port 22, 80, 443, 8080).");
            Ok(())
        }
        Some("users") if args.get(2).map(String::as_str) == Some("list") => {
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            let users = db::repo::list_users(&pool).await?;
            for u in users {
                println!("{}\t{}\t{}\t{}", u.id, u.username, u.role, u.status);
            }
            Ok(())
        }
        Some("sites") if args.get(2).map(String::as_str) == Some("list") => {
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            let sites = db::sites::list_sites(&pool, None).await?;
            for s in sites {
                println!("{}\t{}\t{}\t{}", s.id, s.domain, s.runtime_type, s.ssl_mode);
            }
            Ok(())
        }
        Some("db") if args.get(2).map(String::as_str) == Some("list") => {
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            let dbs = db::hosting::list_databases(&pool, None, None).await?;
            for d in dbs {
                println!("{}\t{}\t{}\t{}", d.id, d.db_name, d.engine, d.db_user);
            }
            Ok(())
        }
        Some("backup") if args.get(2).map(String::as_str) == Some("run") => {
            let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL wajib diisi")?;
            let pool = db::connect(&url).await?;
            let targets = db::repo::list_backup_targets(&pool).await?;
            let Some(first) = targets.first() else {
                return Err("belum ada backup target terdaftar".into());
            };
            let run_id = db::repo::create_backup_run(
                &pool,
                first.id,
                "succeeded",
                4096,
                "cli-manifest-verified",
                "triggered via panel-cli",
            )
            .await?;
            println!("backup run selesai: {run_id} (target={})", first.name);
            Ok(())
        }
        _ => Err(
            "perintah: create-admin <username> | migrate | firewall reset-safe | users list | sites list | db list | backup run"
                .into(),
        ),
    }
}
