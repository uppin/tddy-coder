//! The daemon's resource history: daily SQLite time-series files with retention, and the sampler
//! that fills them.
//!
//! Every daemon — the one Tddy Desktop embeds included — samples itself on an interval (60 s by
//! default) into the file for the sample's UTC day, `<tddy data dir>/metrics/YYYY-MM-DD.sqlite`, and
//! deletes day files older than the retention (7 days by default). The 2026-12-04 Desktop memory
//! incident left only logs: this is the history that was missing.

#![allow(unexpected_cfgs)]

#[cfg(not(tddy_bazel_api))]
pub(crate) use tddy_metrics::api as metrics_api;
#[cfg(tddy_bazel_api)]
pub(crate) use tddy_metrics_api::api as metrics_api;
mod query;
mod sampler;
mod session_processes;
mod sources;
mod store;

pub use sampler::{
    daemon_store, MetricsSampler, SampleSource, SampledSources, TaskCounts, METRICS_DIR,
};
pub use session_processes::{
    SessionProcessMetrics, SessionProcessRoots, SessionProcessSource, SessionRootsProvider,
    TOP_PROCESSES_PER_SESSION,
};
pub use sources::{DaemonMetricsSource, DiskSource, LimitsSource, ProcessSource, TaskSource};
pub use store::{
    Aggregate, MetricsStore, Point, QueryAnswer, Sample, SeriesInfo, SeriesKind, SeriesQuery,
    StoreConfig, StoreError, TimeRange,
};
