//! Scheduler backup otomatis berbasis 5-field cron (`backup_targets.schedule_cron`)
//! dievaluasi dalam zona waktu WIB (`UTC+7` / `Asia/Jakarta`).
//! - Single-flight safe: memakai `crate::admin::BackupGuard` agar tidak bentrok dengan `Run Now`.
//! - Deduplikasi per `(target_id, YYYY-MM-DD HH:MM)` sehingga 1 jadwal hanya jalan 1x per menit.

use chrono::{Datelike, FixedOffset, Timelike, Utc};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};
use uuid::Uuid;

static LAST_FIRED: OnceLock<Mutex<HashMap<Uuid, String>>> = OnceLock::new();

fn last_fired_map() -> &'static Mutex<HashMap<Uuid, String>> {
    LAST_FIRED.get_or_init(|| Mutex::new(HashMap::new()))
}

fn field_matches(field: &str, value: u32, min_val: u32, max_val: u32, is_dow: bool) -> bool {
    let f = field.trim();
    if f.is_empty() {
        return false;
    }
    for part in f.split(',') {
        let part = part.trim();
        let (range_part, step) = match part.split_once('/') {
            Some((r, s)) => {
                let Ok(st) = s.parse::<u32>() else {
                    return false;
                };
                if st == 0 {
                    return false;
                }
                (r, st)
            }
            None => (part, 1),
        };
        let (lo, hi) = if range_part == "*" {
            (min_val, max_val)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let (Ok(mut start), Ok(mut end)) = (a.parse::<u32>(), b.parse::<u32>()) else {
                return false;
            };
            if is_dow {
                if start == 7 {
                    start = 0;
                }
                if end == 7 {
                    end = 0;
                }
            }
            if start > end || start < min_val || end > max_val {
                return false;
            }
            (start, end)
        } else {
            let Ok(mut n) = range_part.parse::<u32>() else {
                return false;
            };
            if is_dow && n == 7 {
                n = 0;
            }
            if n < min_val || n > max_val {
                return false;
            }
            (n, n)
        };
        if value >= lo && value <= hi && (value - lo) % step == 0 {
            return true;
        }
    }
    false
}

/// Evaluasi ekspresi cron 5-field (`min hour dom mon dow`) terhadap waktu `dt_wib`.
pub fn cron_matches(expr: &str, minute: u32, hour: u32, day: u32, month: u32, dow_sun0: u32) -> bool {
    let cols: Vec<&str> = expr.split_whitespace().collect();
    if cols.len() != 5 {
        return false;
    }
    field_matches(cols[0], minute, 0, 59, false)
        && field_matches(cols[1], hour, 0, 23, false)
        && field_matches(cols[2], day, 1, 31, false)
        && field_matches(cols[3], month, 1, 12, false)
        && field_matches(cols[4], dow_sun0, 0, 6, true)
}

fn should_fire_now(target_id: Uuid, minute_key: &str) -> bool {
    let Ok(mut map) = last_fired_map().lock() else {
        return false;
    };
    if map.get(&target_id).map(String::as_str) == Some(minute_key) {
        return false;
    }
    map.insert(target_id, minute_key.to_string());
    true
}

pub async fn run_scheduled_backups(
    pool: &db::PgPool,
    agent_socket: &Path,
    key: &Arc<db::crypto::MasterKey>,
) {
    let Some(wib) = FixedOffset::east_opt(7 * 3600) else {
        return;
    };
    let now = Utc::now().with_timezone(&wib);
    let minute_key = now.format("%Y-%m-%d %H:%M").to_string();
    let dow_sun0 = now.weekday().num_days_from_sunday();

    let targets = match db::repo::list_backup_targets(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "backup_cron: gagal memuat backup_targets");
            return;
        }
    };

    for target in targets {
        if !cron_matches(
            &target.schedule_cron,
            now.minute(),
            now.hour(),
            now.day(),
            now.month(),
            dow_sun0,
        ) {
            continue;
        }
        if !should_fire_now(target.id, &minute_key) {
            continue;
        }
        tracing::info!(
            target = %target.name,
            cron = %target.schedule_cron,
            wib_time = %minute_key,
            "backup_cron: memulai backup terjadwal"
        );
        match crate::admin::execute_target_backup_internal(
            pool,
            agent_socket,
            key,
            &target,
            None,
        )
        .await
        {
            Ok(val) => {
                tracing::info!(target = %target.name, result = %val, "backup_cron: sukses");
            }
            Err(e) => {
                tracing::warn!(target = %target.name, error = ?e, "backup_cron: gagal atau dilewati");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{cron_matches, should_fire_now};
    use uuid::Uuid;

    #[test]
    fn matches_common_cron_schedules() {
        assert!(cron_matches("0 2 * * *", 0, 2, 23, 12, 3));
        assert!(!cron_matches("0 2 * * *", 1, 2, 23, 12, 3));
        assert!(!cron_matches("0 2 * * *", 0, 3, 23, 12, 3));
        assert!(cron_matches("*/15 * * * *", 30, 14, 1, 1, 0));
        assert!(!cron_matches("*/15 * * * *", 10, 14, 1, 1, 0));
        assert!(cron_matches("0 3 * * 7", 0, 3, 5, 1, 0));
        assert!(cron_matches("0 3 * * 0", 0, 3, 5, 1, 0));
        assert!(cron_matches("5,35 1-4 * * 1-5", 35, 3, 10, 6, 2));
        assert!(!cron_matches("5,35 1-4 * * 1-5", 35, 3, 10, 6, 0));
        assert!(!cron_matches("0 2 *", 0, 2, 1, 1, 0));
        assert!(!cron_matches("0 2 * * */0", 0, 2, 1, 1, 0));
    }

    #[test]
    fn deduplicates_same_minute_per_target() {
        let id = Uuid::new_v4();
        assert!(should_fire_now(id, "2026-12-23 02:00"));
        assert!(!should_fire_now(id, "2026-12-23 02:00"));
        assert!(should_fire_now(id, "2026-12-23 02:01"));
    }
}
