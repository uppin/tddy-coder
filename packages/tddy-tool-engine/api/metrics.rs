//! What the two metrics tools need from their host.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use serde_json::Value;
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::api::project_home::ProjectHomePort;

/// What a host that records no metrics answers.
pub const NO_METRICS: &str = "this host records no metrics (metrics_store is disabled)";

/// How a stepped query folds one step's points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricAggregate {
    Avg,
    Min,
    Max,
    Last,
    Rate,
}

/// `ListMetricSeries`, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesListing {
    pub from: SystemTime,
    pub to: SystemTime,
    pub prefix: Option<String>,
}

/// `QueryMetric`, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricQuery {
    pub series: String,
    pub labels: BTreeMap<String, String>,
    pub from: SystemTime,
    pub to: SystemTime,
    pub step: Option<Duration>,
    pub aggregate: MetricAggregate,
    pub max_points: usize,
}

/// What the daemon behind the tools does.
#[async_trait]
pub trait MetricsToolPort: ProjectHomePort {
    async fn list_metric_series(
        &self,
        home: &HomeCaller,
        listing: SeriesListing,
    ) -> Result<Value, String> {
        let _ = (home, listing);
        Err(NO_METRICS.to_string())
    }

    async fn query_metric(&self, home: &HomeCaller, query: MetricQuery) -> Result<Value, String> {
        let _ = (home, query);
        Err(NO_METRICS.to_string())
    }
}
