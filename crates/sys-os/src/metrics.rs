use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use sysinfo::{Disks, System, MINIMUM_CPU_UPDATE_INTERVAL};

#[derive(Debug, Clone)]
pub struct DiskMetric {
    pub mount: String,
    pub total: u64,
    pub available: u64,
}

#[derive(Debug, Clone)]
pub struct HostMetrics {
    pub hostname: String,
    pub os: String,
    pub uptime_secs: u64,
    pub cpu_percent: f32,
    pub cpu_count: u32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub load: [f64; 3],
    pub disks: Vec<DiskMetric>,
}

struct MetricsCache {
    sys: System,
    disks: Disks,
    last_disk_refresh: Instant,
    cpu_primed: bool,
    hostname: String,
    os: String,
}

static CACHE: OnceLock<Mutex<MetricsCache>> = OnceLock::new();

fn cache_lock() -> &'static Mutex<MetricsCache> {
    CACHE.get_or_init(|| {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        Mutex::new(MetricsCache {
            sys,
            disks,
            last_disk_refresh: Instant::now(),
            cpu_primed: false,
            hostname: System::host_name().unwrap_or_else(|| "localhost".into()),
            os: System::long_os_version().unwrap_or_else(|| "Unix".into()),
        })
    })
}

pub async fn collect_host_metrics() -> HostMetrics {
    let needs_prime = cache_lock().lock().map(|c| !c.cpu_primed).unwrap_or(false);
    if needs_prime {
        tokio::time::sleep(MINIMUM_CPU_UPDATE_INTERVAL).await;
    }

    let mut guard = match cache_lock().lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.cpu_primed = true;
    guard.sys.refresh_cpu_usage();
    guard.sys.refresh_memory();
    if guard.last_disk_refresh.elapsed() >= Duration::from_secs(60) {
        guard.disks.refresh(true);
        guard.last_disk_refresh = Instant::now();
    }

    let disks = guard
        .disks
        .list()
        .iter()
        .filter(|d| d.total_space() > 0)
        .take(6)
        .map(|d| DiskMetric {
            mount: d.mount_point().to_string_lossy().into_owned(),
            total: d.total_space(),
            available: d.available_space(),
        })
        .collect();

    let load = System::load_average();
    HostMetrics {
        hostname: guard.hostname.clone(),
        os: guard.os.clone(),
        uptime_secs: System::uptime(),
        cpu_percent: guard.sys.global_cpu_usage(),
        cpu_count: u32::try_from(guard.sys.cpus().len()).unwrap_or(u32::MAX),
        mem_used: guard.sys.used_memory(),
        mem_total: guard.sys.total_memory(),
        load: [load.one, load.five, load.fifteen],
        disks,
    }
}
