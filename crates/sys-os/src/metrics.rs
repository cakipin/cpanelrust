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

pub async fn collect_host_metrics() -> HostMetrics {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    tokio::time::sleep(MINIMUM_CPU_UPDATE_INTERVAL).await;
    sys.refresh_cpu_usage();

    let disks = Disks::new_with_refreshed_list()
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
        hostname: System::host_name().unwrap_or_else(|| "localhost".into()),
        os: System::long_os_version().unwrap_or_else(|| "Unix".into()),
        uptime_secs: System::uptime(),
        cpu_percent: sys.global_cpu_usage(),
        cpu_count: u32::try_from(sys.cpus().len()).unwrap_or(u32::MAX),
        mem_used: sys.used_memory(),
        mem_total: sys.total_memory(),
        load: [load.one, load.five, load.fifteen],
        disks,
    }
}
