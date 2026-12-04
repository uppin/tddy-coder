//! The standard sample sources.
//!
//! Series (gauges unless noted): `process_resident_memory_bytes`, `process_open_fds`,
//! `process_threads`, `process_cpu_seconds_total` (counter); `tokio_alive_tasks`,
//! `tddy_tasks{state}`; `disk_free_bytes`, `disk_total_bytes` (the data directory's filesystem),
//! `tddy_metrics_dir_bytes`; and per limit `tddy_limit_{capacity,depth,high_water}` plus the
//! counters `tddy_limit_{rejected,dropped}_total`, labelled `limit` and `kind`.

use std::path::PathBuf;
use std::sync::Arc;

use crate::sampler::{SampleSource, TaskCounts};
use crate::store::Sample;

/// This process: resident memory, descriptors, threads, CPU time.
pub struct ProcessSource;

impl ProcessSource {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for ProcessSource {
    fn default() -> Self {
        Self::new()
    }
}

impl SampleSource for ProcessSource {
    fn name(&self) -> &'static str {
        "process"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(metrics-store): implement over `tddy_metrics::process_stats::ProcessStats::sample`.
        Ok(Vec::new())
    }
}

/// Live tokio tasks and the task registry's tasks by state.
pub struct TaskSource {
    tasks: TaskCounts,
}

impl TaskSource {
    #[must_use]
    pub fn new(tasks: TaskCounts) -> Self {
        Self { tasks }
    }
}

impl SampleSource for TaskSource {
    fn name(&self) -> &'static str {
        "tasks"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(metrics-store): implement
        let _ = &self.tasks;
        Ok(Vec::new())
    }
}

/// The data directory's filesystem, and the metrics directory's own size.
pub struct DiskSource {
    fs: Arc<dyn tddy_fs::Fs>,
    data_dir: PathBuf,
    metrics_dir: PathBuf,
}

impl DiskSource {
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs::Fs>, data_dir: PathBuf, metrics_dir: PathBuf) -> Self {
        Self {
            fs,
            data_dir,
            metrics_dir,
        }
    }
}

impl SampleSource for DiskSource {
    fn name(&self) -> &'static str {
        "disk"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(metrics-store): implement
        let _ = (&self.fs, &self.data_dir, &self.metrics_dir);
        Ok(Vec::new())
    }
}

/// Every limit registered with a [`tddy_limits::LimitRegistry`].
pub struct LimitsSource {
    limits: tddy_limits::LimitRegistry,
}

impl LimitsSource {
    #[must_use]
    pub fn new(limits: tddy_limits::LimitRegistry) -> Self {
        Self { limits }
    }
}

impl SampleSource for LimitsSource {
    fn name(&self) -> &'static str {
        "limits"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(metrics-store): implement
        let _ = &self.limits;
        Ok(Vec::new())
    }
}

/// Every counter and gauge of the daemon's Prometheus registry — RPC calls per listener, LiveKit
/// reconnects, joins, publish failures, `set_metadata` timeouts.
pub struct DaemonMetricsSource {
    metrics: Arc<tddy_metrics::DaemonMetrics>,
}

impl DaemonMetricsSource {
    #[must_use]
    pub fn new(metrics: Arc<tddy_metrics::DaemonMetrics>) -> Self {
        Self { metrics }
    }
}

impl SampleSource for DaemonMetricsSource {
    fn name(&self) -> &'static str {
        "daemon-metrics"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(connection-series): implement over `DaemonMetrics::samples`.
        let _ = &self.metrics;
        Ok(Vec::new())
    }
}
