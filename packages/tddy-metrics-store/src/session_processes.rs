//! Every live session's processes: the tree under each session's roots, walked on every tick.
//!
//! Series, each labelled `session` and `source` (`walk`): `session_memory_footprint_bytes`,
//! `session_rss_bytes`, `session_process_count` (gauges) and `session_cpu_seconds_total` (counter,
//! including the time of children the tree already reaped). The [`TOP_PROCESSES_PER_SESSION`]
//! largest processes by footprint are recorded individually as `session_process_footprint_bytes`
//! and `session_process_rss_bytes`, labelled also `pid`, `ppid` and `command`.
//!
//! A session whose tree cannot be walked — its root has exited, or a process in it may not be
//! inspected — records nothing that tick, and is logged; the other sessions are still recorded.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::metrics_api::{ProcessReader, ProcessTree};

use crate::sampler::SampleSource;
use crate::store::{Sample, SeriesKind};

/// How many of a session's processes are recorded individually.
pub const TOP_PROCESSES_PER_SESSION: usize = 5;

/// One live session, and the pids its processes descend from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProcessRoots {
    pub session_id: String,
    pub pids: Vec<u32>,
}

/// Every live session's roots, asked on each tick.
pub type SessionRootsProvider = Arc<dyn Fn() -> Vec<SessionProcessRoots> + Send + Sync>;

/// `metrics_store.session_processes`: off, or on with the provider of the sessions' roots.
pub enum SessionProcessMetrics {
    Off,
    On(SessionRootsProvider),
}

/// Walks each live session's process tree.
pub struct SessionProcessSource {
    processes: Arc<dyn ProcessReader>,
    roots: SessionRootsProvider,
}

impl SessionProcessSource {
    #[must_use]
    pub fn new(processes: Arc<dyn ProcessReader>, roots: SessionRootsProvider) -> Self {
        Self { processes, roots }
    }
}

impl SampleSource for SessionProcessSource {
    fn name(&self) -> &'static str {
        "session_processes"
    }

    fn sample(&self) -> Result<Vec<Sample>, String> {
        let mut samples = Vec::new();
        for roots in (self.roots)() {
            match self.processes.walk(&roots.pids) {
                Ok(tree) => samples.extend(series_for(&roots.session_id, &tree)),
                Err(error) => {
                    log::warn!(
                        target: "tddy_metrics_store",
                        "session {}: walking its process tree failed: {error}",
                        roots.session_id
                    );
                }
            }
        }
        Ok(samples)
    }
}

/// One walk's six series for `session`: the four totals and the
/// [`TOP_PROCESSES_PER_SESSION`] largest processes by footprint, each labelled with its
/// `pid`, `ppid` and `command`.
fn series_for(session: &str, tree: &ProcessTree) -> Vec<Sample> {
    let labels = |labels: &[(&str, String)]| -> BTreeMap<String, String> {
        let mut labelled = BTreeMap::new();
        labelled.insert("session".to_string(), session.to_string());
        labelled.insert("source".to_string(), "walk".to_string());
        for (key, value) in labels {
            labelled.insert((*key).to_string(), value.clone());
        }
        labelled
    };
    let mut samples = vec![
        Sample {
            name: "session_memory_footprint_bytes".to_string(),
            labels: labels(&[]),
            kind: SeriesKind::Gauge,
            unit: "bytes".to_string(),
            value: tree.footprint_bytes() as f64,
        },
        Sample {
            name: "session_rss_bytes".to_string(),
            labels: labels(&[]),
            kind: SeriesKind::Gauge,
            unit: "bytes".to_string(),
            value: tree.resident_bytes() as f64,
        },
        Sample {
            name: "session_cpu_seconds_total".to_string(),
            labels: labels(&[]),
            kind: SeriesKind::Counter,
            unit: "seconds".to_string(),
            value: tree.cpu_seconds(),
        },
        Sample {
            name: "session_process_count".to_string(),
            labels: labels(&[]),
            kind: SeriesKind::Gauge,
            unit: "count".to_string(),
            value: tree.process_count() as f64,
        },
    ];
    for process in tree.largest_by_footprint(TOP_PROCESSES_PER_SESSION) {
        let who = &[
            ("pid", process.pid.to_string()),
            ("ppid", process.ppid.to_string()),
            ("command", process.command.clone()),
        ];
        samples.push(Sample {
            name: "session_process_footprint_bytes".to_string(),
            labels: labels(who),
            kind: SeriesKind::Gauge,
            unit: "bytes".to_string(),
            value: process.footprint_bytes as f64,
        });
        samples.push(Sample {
            name: "session_process_rss_bytes".to_string(),
            labels: labels(who),
            kind: SeriesKind::Gauge,
            unit: "bytes".to_string(),
            value: process.resident_bytes as f64,
        });
    }
    samples
}
