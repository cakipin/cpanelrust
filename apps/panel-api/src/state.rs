use crate::config::Config;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;

pub const METRICS_HISTORY_CAPACITY: usize = 360;

#[derive(Clone, Debug, Serialize)]
pub struct MetricSample {
    pub ts: i64,
    pub cpu_percent: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub load_one: f64,
}

#[derive(Clone)]
pub struct AppState {
    pub pool: db::PgPool,
    pub key: Arc<db::crypto::MasterKey>,
    pub cfg: Arc<Config>,
    pub dynamic_panel_origin: Arc<RwLock<Option<String>>>,
    pub metrics_history: Arc<RwLock<VecDeque<MetricSample>>>,
}
