//! The orchestrator's metrics tools: arguments read into a listing or a query — times in RFC 3339 or
//! relative to now, labels, step and aggregate — and refused, naming the argument, when they make no
//! sense. The store behind them is the daemon's (`tddy-daemon-rpc`); here a port double records
//! what it was asked.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_tool_engine::metrics_tools::{
    execute_metrics_tool, MetricAggregate, MetricQuery, MetricsToolPort, SeriesListing,
    LIST_METRIC_SERIES, MAX_POINTS, QUERY_METRIC,
};
use tddy_tool_engine::project_home_disk_refresh::RefreshQueued;
use tddy_tool_engine::project_home_tools::{
    ListProjectSessionsResult, ListedSession, ProjectHomePort,
};
use tddy_tool_engine::project_home_worktree_tools::WorktreeEntry;
use tddy_tool_engine::session_follow::{SessionActivity, ToolCallBodies, TranscriptItem};
use tddy_tool_engine::start_options::{StartOptions, StartOptionsQuery};
use tddy_tool_engine_api::api::start_ledger::{StartHandle, StartLedgerRecord};
use tddy_tool_engine_api::api::start_session_args::StartSessionArgs;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_worktree_service_rules::session_git_ops::PushIdentity;
use tddy_worktree_service_rules::session_target::{HomeCaller, SessionTarget, TargetRecord};

/// 2026-12-04T12:00:00Z.
fn noon() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_342_400 + 12 * 3600)
}

fn hours(n: u64) -> Duration {
    Duration::from_secs(n * 3600)
}

fn an_orchestrator() -> HomeCaller {
    HomeCaller {
        session_id: "main-session".to_string(),
        project_id: "proj-a".to_string(),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Asked {
    Listing(SeriesListing),
    Query(MetricQuery),
}

#[derive(Default)]
struct RecordingMetrics {
    asked: Mutex<Vec<Asked>>,
}

impl RecordingMetrics {
    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl MetricsToolPort for RecordingMetrics {
    async fn list_metric_series(
        &self,
        _: &HomeCaller,
        listing: SeriesListing,
    ) -> Result<Value, String> {
        self.asked.lock().unwrap().push(Asked::Listing(listing));
        Ok(json!({ "series": [] }))
    }
    async fn query_metric(&self, _: &HomeCaller, query: MetricQuery) -> Result<Value, String> {
        self.asked.lock().unwrap().push(Asked::Query(query));
        Ok(json!({ "points": [], "truncated": false }))
    }
}

#[async_trait]
impl ProjectHomePort for RecordingMetrics {
    fn git_program(&self) -> anyhow::Result<tddy_git_exec_contract::GitProgram> {
        Ok(tddy_workspace_bins::git_stub::git_program())
    }

    fn worktree_files(
        &self,
    ) -> anyhow::Result<
        std::sync::Arc<dyn tddy_worktree_service_api::api::worktree_files::WorktreeFiles>,
    > {
        panic!("worktree_files: this suite reads no worktree")
    }

    async fn run_git_op(
        &self,
        _target: SessionTarget,
        _op: tddy_worktree_service_rules::session_git_ops::GitOp,
        _identity: PushIdentity,
    ) -> Result<
        tddy_worktree_service_rules::session_git_ops::GitOpOutcome,
        tddy_worktree_service_rules::session_git_ops::GitOpError,
    > {
        panic!("run_git_op: this suite runs no git operation")
    }

    async fn target_records(&self) -> anyhow::Result<Vec<TargetRecord>> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn list_sessions(&self, _: &str, _: &str) -> anyhow::Result<Vec<ListedSession>> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn list_peer_sessions(&self, _: &str, _: &str) -> ListProjectSessionsResult {
        ListProjectSessionsResult {
            sessions: Vec::new(),
            unreachable_hosts: Vec::new(),
        }
    }
    async fn start_session(
        &self,
        _: &str,
        _: &str,
        _: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn get_session_start(&self, _: &str, _: &str) -> anyhow::Result<StartLedgerRecord> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn cancel_session_start(&self, _: &str, _: &str) -> anyhow::Result<()> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn push_identity(&self, _: &SessionTarget) -> anyhow::Result<PushIdentity> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn list_worktrees(&self, _: &str) -> anyhow::Result<Vec<WorktreeEntry>> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn session_activity(&self, _: &SessionTarget) -> anyhow::Result<SessionActivity> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn session_transcript(&self, _: &SessionTarget) -> anyhow::Result<Vec<TranscriptItem>> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn session_tool_call(
        &self,
        _: &SessionTarget,
        _: &str,
    ) -> anyhow::Result<Option<ToolCallBodies>> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn start_options(&self, _: &str, _: StartOptionsQuery) -> anyhow::Result<StartOptions> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn terminate_session(
        &self,
        _: &SessionTarget,
    ) -> anyhow::Result<tddy_tool_engine::project_home_terminate::TerminationAnswer> {
        anyhow::bail!("not used by the metrics tools")
    }
    async fn refresh_worktree_disk_usage(
        &self,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<RefreshQueued> {
        anyhow::bail!("not used by the metrics tools")
    }
}

async fn call(port: &RecordingMetrics, tool: &str, args: Value) -> ToolOutcome {
    execute_metrics_tool(port, &an_orchestrator(), tool, &args.to_string(), noon()).await
}

fn rss_since(from: SystemTime) -> MetricQuery {
    MetricQuery {
        series: "process_resident_memory_bytes".to_string(),
        labels: BTreeMap::new(),
        from,
        to: noon(),
        step: None,
        aggregate: MetricAggregate::Avg,
        max_points: MAX_POINTS,
    }
}

#[tokio::test]
async fn a_relative_from_is_resolved_against_now() {
    // Given
    let port = RecordingMetrics::default();

    // When
    call(
        &port,
        QUERY_METRIC,
        json!({ "series": "process_resident_memory_bytes", "from": "-2h" }),
    )
    .await;

    // Then
    assert_eq!(
        port.asked(),
        vec![Asked::Query(rss_since(noon() - hours(2)))]
    );
}

#[tokio::test]
async fn an_rfc3339_from_is_read_as_that_instant() {
    // Given
    let port = RecordingMetrics::default();

    // When
    call(
        &port,
        QUERY_METRIC,
        json!({ "series": "process_resident_memory_bytes", "from": "2026-12-04T09:00:00Z" }),
    )
    .await;

    // Then
    assert_eq!(
        port.asked(),
        vec![Asked::Query(rss_since(noon() - hours(3)))]
    );
}

#[tokio::test]
async fn a_query_carries_its_labels_step_and_aggregate() {
    // Given
    let port = RecordingMetrics::default();

    // When
    call(
        &port,
        QUERY_METRIC,
        json!({
            "series": "tddy_rpc_requests_total",
            "labels": { "listener": "desktop" },
            "from": "-1h",
            "step_secs": 300,
            "aggregate": "rate"
        }),
    )
    .await;

    // Then
    assert_eq!(
        port.asked(),
        vec![Asked::Query(MetricQuery {
            series: "tddy_rpc_requests_total".to_string(),
            labels: BTreeMap::from([("listener".to_string(), "desktop".to_string())]),
            from: noon() - hours(1),
            to: noon(),
            step: Some(Duration::from_secs(300)),
            aggregate: MetricAggregate::Rate,
            max_points: MAX_POINTS,
        })]
    );
}

#[tokio::test]
async fn a_listing_without_a_range_covers_the_last_day_and_keeps_its_prefix() {
    // Given
    let port = RecordingMetrics::default();

    // When
    call(
        &port,
        LIST_METRIC_SERIES,
        json!({ "prefix": "tddy_limit_" }),
    )
    .await;

    // Then
    assert_eq!(
        port.asked(),
        vec![Asked::Listing(SeriesListing {
            from: noon() - hours(24),
            to: noon(),
            prefix: Some("tddy_limit_".to_string()),
        })]
    );
}

#[tokio::test]
async fn from_after_to_is_refused_naming_both() {
    // Given
    let port = RecordingMetrics::default();

    // When
    let refused = call(
        &port,
        QUERY_METRIC,
        json!({ "series": "process_threads", "from": "-1h", "to": "-2h" }),
    )
    .await;

    // Then
    assert!(
        refused.is_error
            && refused.error_message.contains("from")
            && refused.error_message.contains("to"),
        "{}",
        refused.error_message
    );
    assert_eq!(port.asked(), vec![]);
}

#[tokio::test]
async fn an_unknown_aggregate_is_refused_naming_the_allowed_ones() {
    // Given
    let port = RecordingMetrics::default();

    // When
    let refused = call(
        &port,
        QUERY_METRIC,
        json!({ "series": "process_threads", "from": "-1h", "aggregate": "p99" }),
    )
    .await;

    // Then
    assert!(
        refused.is_error
            && refused.error_message.contains("p99")
            && refused.error_message.contains("rate"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn a_query_without_a_series_is_refused() {
    // Given
    let port = RecordingMetrics::default();

    // When
    let refused = call(&port, QUERY_METRIC, json!({ "from": "-1h" })).await;

    // Then
    assert!(
        refused.is_error && refused.error_message.contains("series"),
        "{}",
        refused.error_message
    );
}
