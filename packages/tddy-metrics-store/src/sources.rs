//! The standard sample sources.
//!
//! Series (gauges unless noted): `process_resident_memory_bytes`, `process_open_fds`,
//! `process_threads`, `process_cpu_seconds_total` (counter); `tokio_alive_tasks`,
//! `tddy_tasks{state}`; `disk_free_bytes`, `disk_total_bytes` (the data directory's filesystem),
//! `tddy_metrics_dir_bytes`; and per limit `tddy_limit_{capacity,depth,high_water}` plus the
//! counters `tddy_limit_{rejected,dropped}_total`, labelled `limit` and `kind`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::api::SeriesKind;
use crate::metrics_api::{MetricSample, MetricsRecorder, ProcessReader};
use crate::sampler::{SampleSource, TaskCounts};
use crate::store::Sample;

fn gauge(name: &str, unit: &str, value: f64) -> Sample {
    Sample {
        name: name.to_string(),
        labels: BTreeMap::new(),
        kind: SeriesKind::Gauge,
        unit: unit.to_string(),
        value,
    }
}

fn limit_sample(
    name: &str,
    labels: &BTreeMap<String, String>,
    kind: SeriesKind,
    unit: &str,
    value: f64,
) -> Sample {
    Sample {
        name: name.to_string(),
        labels: labels.clone(),
        kind,
        unit: unit.to_string(),
        value,
    }
}

/// True when every component of `prefix` matches the leading components of `target`, in order
/// (the mount-selection rule of `tddy-host-service`'s `select_mount_for_path`, copied so this
/// crate does not depend on it).
fn is_component_prefix(prefix: &std::path::Path, target: &std::path::Path) -> bool {
    let mut target_components = target.components();
    for prefix_component in prefix.components() {
        match target_components.next() {
            Some(component) if component == prefix_component => {}
            _ => return false,
        }
    }
    true
}

/// This process: resident memory, descriptors, threads, CPU time.
pub struct ProcessSource {
    processes: Arc<dyn ProcessReader>,
}

impl ProcessSource {
    #[must_use]
    pub fn new(processes: Arc<dyn ProcessReader>) -> Self {
        Self { processes }
    }
}

impl SampleSource for ProcessSource {
    fn name(&self) -> &'static str {
        "process"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        let snapshot = self
            .processes
            .snapshot()
            .map_err(|error| error.to_string())?;
        Ok(vec![
            gauge(
                "process_resident_memory_bytes",
                "bytes",
                snapshot.resident_bytes as f64,
            ),
            gauge("process_open_fds", "count", snapshot.open_fds as f64),
            gauge("process_threads", "count", snapshot.threads as f64),
            Sample {
                name: "process_cpu_seconds_total".to_string(),
                labels: BTreeMap::new(),
                kind: SeriesKind::Counter,
                unit: "seconds".to_string(),
                value: snapshot.cpu_seconds,
            },
        ])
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
        let mut samples = Vec::new();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            samples.push(gauge(
                "tokio_alive_tasks",
                "count",
                handle.metrics().num_alive_tasks() as f64,
            ));
        }
        for (state, count) in (self.tasks)() {
            let mut sample = gauge("tddy_tasks", "count", count as f64);
            sample.labels.insert("state".to_string(), state);
            samples.push(sample);
        }
        Ok(samples)
    }
}

/// The data directory's filesystem, and the metrics directory's own size.
pub struct DiskSource {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    data_dir: PathBuf,
    metrics_dir: PathBuf,
}

impl DiskSource {
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>, data_dir: PathBuf, metrics_dir: PathBuf) -> Self {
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
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let data_dir = self.data_dir.clone();
        let mount = disks
            .list()
            .iter()
            .filter(|disk| is_component_prefix(disk.mount_point(), &data_dir))
            .max_by_key(|disk| disk.mount_point().components().count())
            .ok_or_else(|| format!("no filesystem mounts {}", data_dir.display()))?;
        let mut samples = vec![
            gauge("disk_free_bytes", "bytes", mount.available_space() as f64),
            gauge("disk_total_bytes", "bytes", mount.total_space() as f64),
        ];
        let mut metrics_bytes: u64 = 0;
        match self.fs.read_dir(&self.metrics_dir) {
            Ok(entries) => {
                for entry in entries {
                    if let Ok(metadata) = self.fs.metadata(&entry) {
                        metrics_bytes += metadata.len;
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        samples.push(gauge(
            "tddy_metrics_dir_bytes",
            "bytes",
            metrics_bytes as f64,
        ));
        Ok(samples)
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
        let mut samples = Vec::new();
        for reading in self.limits.readings() {
            let mut labels = BTreeMap::new();
            labels.insert("limit".to_string(), reading.name.clone());
            labels.insert("kind".to_string(), reading.kind.as_str().to_string());
            for (key, value) in &reading.labels {
                labels.insert(key.clone(), value.clone());
            }
            if let Some(capacity) = reading.capacity {
                samples.push(limit_sample(
                    "tddy_limit_capacity",
                    &labels,
                    SeriesKind::Gauge,
                    "count",
                    capacity as f64,
                ));
            }
            samples.push(limit_sample(
                "tddy_limit_depth",
                &labels,
                SeriesKind::Gauge,
                "count",
                reading.depth as f64,
            ));
            samples.push(limit_sample(
                "tddy_limit_high_water",
                &labels,
                SeriesKind::Gauge,
                "count",
                reading.high_water as f64,
            ));
            samples.push(limit_sample(
                "tddy_limit_rejected_total",
                &labels,
                SeriesKind::Counter,
                "count",
                reading.rejected_total as f64,
            ));
            samples.push(limit_sample(
                "tddy_limit_dropped_total",
                &labels,
                SeriesKind::Counter,
                "count",
                reading.dropped_total as f64,
            ));
        }
        Ok(samples)
    }
}

/// Every counter and gauge of the daemon's Prometheus registry — RPC calls per listener, LiveKit
/// reconnects, joins, publish failures, `set_metadata` timeouts.
pub struct DaemonMetricsSource {
    metrics: Arc<dyn MetricsRecorder>,
}

impl DaemonMetricsSource {
    #[must_use]
    pub fn new(metrics: Arc<dyn MetricsRecorder>) -> Self {
        Self { metrics }
    }
}

impl SampleSource for DaemonMetricsSource {
    fn name(&self) -> &'static str {
        "daemon-metrics"
    }
    fn sample(&self) -> Result<Vec<Sample>, String> {
        Ok(self
            .metrics
            .samples()
            .into_iter()
            .map(
                |MetricSample {
                     name,
                     labels,
                     value,
                     counter,
                 }| Sample {
                    name,
                    labels: labels.into_iter().collect(),
                    kind: if counter {
                        SeriesKind::Counter
                    } else {
                        SeriesKind::Gauge
                    },
                    unit: "count".to_string(),
                    value,
                },
            )
            .collect())
    }
}
