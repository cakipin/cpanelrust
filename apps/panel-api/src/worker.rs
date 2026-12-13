//! Background crash recovery loop (`REL-03`) & auto-revoke akun SFTP kedaluwarsa (TTL).
use crate::agent_client;
use std::path::PathBuf;
use std::time::Duration;

pub fn spawn_recovery_loop(pool: db::PgPool, agent_socket: PathBuf) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        let mut tick: u64 = 0;
        loop {
            interval.tick().await;
            tick = tick.wrapping_add(1);
            match db::jobs::recover_stale_jobs(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::warn!(recovered = n, "crash recovery memindahkan job stale"),
                Err(e) => tracing::error!(error = %e, "recover_stale_jobs gagal"),
            }
            if tick % 4 == 0 {
                crate::security_suite::run_autoban_maintenance(&pool, &agent_socket).await;
            }
            match db::sites::list_expired_ftp_users(&pool).await {
                Ok(expired) => {
                    for (id, uname) in expired {
                        match agent_client::delete_sftp_user(agent_socket.clone(), uname.clone())
                            .await
                        {
                            Ok(_) => {
                                let _ = db::sites::mark_ftp_user_expired(&pool, id).await;
                                tracing::info!(username = %uname, "SFTP user kedaluwarsa dicabut otomatis");
                            }
                            Err(e) => {
                                tracing::warn!(username = %uname, error = %e, "gagal cabut SFTP user kedaluwarsa");
                            }
                        }
                    }
                }
                Err(e) => tracing::error!(error = %e, "list_expired_ftp_users gagal"),
            }
        }
    });
}
