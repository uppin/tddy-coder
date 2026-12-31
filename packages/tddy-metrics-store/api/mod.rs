//! What other modules may know of the daemon's resource history: the values a reader sees and the
//! port it reads them through. `tddy-metrics-store` implements it; a wiring node passes the
//! implementation in.

mod series;

pub use series::{
    Aggregate, MetricHistory, Point, QueryAnswer, SeriesInfo, SeriesKind, SeriesQuery,
    SessionProcessRoots, StoreError, TimeRange,
};
