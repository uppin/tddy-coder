//! Recorded series as values, and the port that reads them.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, SystemTime};

/// Whether a series is a level (gauge) or a running total (counter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SeriesKind {
    Gauge,
    Counter,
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

/// One live session, and the pids its processes descend from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProcessRoots {
    pub session_id: String,
    pub pids: Vec<u32>,
}

/// The daemon's recorded series, as a reader sees them.
pub trait MetricHistory: Send + Sync {
    /// Every series recorded in `range`.
    fn list_series(&self, range: TimeRange) -> Result<Vec<SeriesInfo>, StoreError>;

    /// The points of one series over its range, in time order.
    fn query(&self, query: &SeriesQuery) -> Result<QueryAnswer, StoreError>;
}
