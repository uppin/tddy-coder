//! The sampler and the daemon's assembly of it.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::api::StoreError;
use crate::metrics_api::ProcessReader;
use crate::session_processes::{SessionProcessMetrics, SessionProcessSource};
use crate::sources::{DiskSource, LimitsSource, ProcessSource, TaskSource};
use crate::store::{MetricsStore, Sample, StoreConfig};

/// Where the daemon's day files live, under its data directory.
pub const METRICS_DIR: &str = "metrics";

/// Something the sampler reads on every tick.
pub trait SampleSource: Send + Sync {
    /// For logs: which source failed.
    fn name(&self) -> &'static str;
    fn sample(&self) -> Result<Vec<Sample>, String>;
}

/// How many tasks the daemon's task registry holds, by state.
pub type TaskCounts = Arc<dyn Fn() -> Vec<(String, u64)> + Send + Sync>;

/// Reads every source and records what they answered.
pub struct MetricsSampler {
    store: Arc<MetricsStore>,
    sources: Vec<Arc<dyn SampleSource>>,
}

impl MetricsSampler {
    #[must_use]
    pub fn new(store: Arc<MetricsStore>, sources: Vec<Arc<dyn SampleSource>>) -> Self {
        Self { store, sources }
    }

    /// Read every source once and record the samples at `at`. A source that fails is logged and
    /// skipped; the others are still recorded. Answers how many samples were recorded.
    pub fn tick(&self, at: SystemTime) -> Result<usize, StoreError> {
        let mut samples = Vec::new();
        for source in &self.sources {
            match source.sample() {
                Ok(mut from_source) => samples.append(&mut from_source),
                Err(error) => {
                    log::warn!("metrics source {} failed: {error}", source.name());
                }
            }
        }
        let recorded = samples.len();
        self.store.record(at, &samples)?;
        Ok(recorded)
    }

    /// Tick every `interval` (missed ticks skipped) until the task is aborted.
    pub async fn run(self, interval: Duration) {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if let Err(error) = self.tick(SystemTime::now()) {
                log::warn!("metrics sampler tick failed: {error}");
            }
        }
    }

    /// Add one source beyond the standard set the daemon's wiring provides.
    pub fn with_source(mut self, source: Arc<dyn SampleSource>) -> Self {
        self.sources.push(source);
        self
    }
}

/// What the standard sources read.
pub struct SampledSources {
    /// Every limit the daemon registered.
    pub limits: tddy_limits::LimitRegistry,
    /// The task registry's tasks by state.
    pub tasks: TaskCounts,
    /// What reads this process and the sessions' process trees.
    pub processes: Arc<dyn ProcessReader>,
    /// Whether each live session's process tree is recorded.
    pub sessions: SessionProcessMetrics,
}

/// The daemon's store under `<data_dir>/metrics`, and a sampler over the standard sources: the
/// process, the task registry, the data directory's disk, every limit, and — when
/// [`SampledSources::sessions`] is [`SessionProcessMetrics::On`] — every live session's process tree.
pub fn daemon_store(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    data_dir: &Path,
    config: StoreConfig,
    sampled: SampledSources,
    now: SystemTime,
) -> Result<(Arc<MetricsStore>, MetricsSampler), StoreError> {
    let SampledSources {
        limits,
        tasks,
        processes,
        sessions,
    } = sampled;
    let metrics_dir = data_dir.join(METRICS_DIR);
    let store = Arc::new(MetricsStore::open(
        Arc::clone(&fs),
        &metrics_dir,
        config,
        now,
    )?);
    let mut sources: Vec<Arc<dyn SampleSource>> = vec![
        Arc::new(ProcessSource::new(Arc::clone(&processes))),
        Arc::new(TaskSource::new(tasks)),
        Arc::new(DiskSource::new(fs, data_dir.to_path_buf(), metrics_dir)),
        Arc::new(LimitsSource::new(limits)),
    ];
    let sources = match sessions {
        SessionProcessMetrics::Off => sources,
        SessionProcessMetrics::On(roots) => {
            sources.push(Arc::new(SessionProcessSource::new(processes, roots)));
            sources
        }
    };
    let sampler = MetricsSampler::new(Arc::clone(&store), sources);
    Ok((store, sampler))
}
