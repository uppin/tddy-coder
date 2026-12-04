//! The day-file store.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How the store keeps its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreConfig {
    /// Day files whose day ended more than this many days before "now" are deleted.
    pub retention_days: u32,
}

/// Whether a series is a level (gauge) or a running total (counter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SeriesKind {
    Gauge,
    Counter,
}

/// One value of one series at one instant (the instant is given to [`MetricsStore::record`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub kind: SeriesKind,
    /// `bytes`, `seconds`, `count`, … — free text, shown to readers.
    pub unit: String,
    pub value: f64,
}

/// A closed range of instants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub from: SystemTime,
    pub to: SystemTime,
}

/// A series recorded in some range, and when it was first and last sampled there.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesInfo {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub kind: SeriesKind,
    pub unit: String,
    pub first: SystemTime,
    pub last: SystemTime,
}

/// How a stepped query folds the points of one step into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregate {
    Avg,
    Min,
    Max,
    Last,
    /// Per-second increase over the step. Counters only.
    Rate,
}

/// The points of one series over a range.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesQuery {
    pub name: String,
    /// Exactly these labels (a series whose labels differ is another series).
    pub labels: BTreeMap<String, String>,
    pub range: TimeRange,
    /// With a step, one aggregated point per step (at the step's start); without, every sample.
    pub step: Option<Duration>,
    pub aggregate: Aggregate,
    /// At most this many points are answered; past it the answer says it was truncated.
    pub max_points: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub at: SystemTime,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryAnswer {
    pub points: Vec<Point>,
    pub truncated: bool,
}

#[derive(Debug)]
pub enum StoreError {
    Sqlite(String),
    Io(std::io::Error),
    /// `rate` asked of a series that is not a counter.
    NotACounter {
        name: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(e) => write!(f, "metrics store: {e}"),
            Self::Io(e) => write!(f, "metrics store: {e}"),
            Self::NotACounter { name } => {
                write!(f, "rate needs a counter series, and {name} is a gauge")
            }
        }
    }
}

impl std::error::Error for StoreError {}

/// The day files under one directory.
pub struct MetricsStore {
    fs: Arc<dyn tddy_fs::Fs>,
    dir: PathBuf,
    config: StoreConfig,
}

impl MetricsStore {
    /// Open the store in `dir` (created if missing), deleting day files past the retention as of
    /// `now`.
    pub fn open(
        fs: Arc<dyn tddy_fs::Fs>,
        dir: &Path,
        config: StoreConfig,
        now: SystemTime,
    ) -> Result<Self, StoreError> {
        // TODO(metrics-store): implement — create `dir`, purge expired files.
        let _ = now;
        Ok(Self {
            fs,
            dir: dir.to_path_buf(),
            config,
        })
    }

    /// The directory holding the day files.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Record `samples` taken at `at`, into the file for `at`'s UTC day. Crossing into a new day
    /// opens that day's file and purges expired ones.
    pub fn record(&self, at: SystemTime, samples: &[Sample]) -> Result<(), StoreError> {
        // TODO(metrics-store): implement
        let _ = (at, samples, &self.fs, self.config);
        Ok(())
    }

    /// Every series recorded in `range`.
    pub fn list_series(&self, range: TimeRange) -> Result<Vec<SeriesInfo>, StoreError> {
        // TODO(metrics-store): implement
        let _ = range;
        Ok(Vec::new())
    }

    /// The points of one series over its range, across day files, in time order.
    pub fn query(&self, query: &SeriesQuery) -> Result<QueryAnswer, StoreError> {
        // TODO(metrics-store): implement
        let _ = query;
        Ok(QueryAnswer {
            points: Vec::new(),
            truncated: false,
        })
    }

    /// Delete the day files past the retention as of `now`; answers the files deleted.
    pub fn purge_expired(&self, now: SystemTime) -> Result<Vec<PathBuf>, StoreError> {
        // TODO(metrics-store): implement
        let _ = now;
        Ok(Vec::new())
    }
}
