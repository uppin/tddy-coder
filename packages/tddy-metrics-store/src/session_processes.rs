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

use std::sync::Arc;

use crate::sampler::SampleSource;
use crate::store::Sample;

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
    roots: SessionRootsProvider,
}

impl SessionProcessSource {
    #[must_use]
    pub fn new(roots: SessionRootsProvider) -> Self {
        Self { roots }
    }
}

impl SampleSource for SessionProcessSource {
    fn name(&self) -> &'static str {
        "session_processes"
    }

    fn sample(&self) -> Result<Vec<Sample>, String> {
        // TODO(session-process-metrics): implement — per session, tddy_metrics::process_tree::
        // ProcessTree::walk(&roots.pids); on Ok the six series, on Err a log::warn! naming the
        // session and nothing for it.
        let _ = &self.roots;
        Ok(Vec::new())
    }
}
