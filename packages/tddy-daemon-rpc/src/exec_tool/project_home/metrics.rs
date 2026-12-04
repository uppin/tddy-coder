//! The two metrics tools answered on this host (`#bounds` 12/13), over the daemon's
//! `MetricsStore`. The role gate is upstream ([`super::caller::project_home_caller`]): every caller
//! here is an orchestrator.

use async_trait::async_trait;
use tddy_tool_engine::metrics_tools::MetricsToolPort;

use super::DaemonProjectHome;

// TODO(metrics-tools): implement `list_metric_series` and `query_metric` over `self.metrics_store`
// (answer `NO_METRICS` when it is `None`).
#[async_trait]
impl MetricsToolPort for DaemonProjectHome {}
