//! Acceptance: an orchestrator lists the series this host recorded and queries one over a range —
//! aggregated per step, as a rate for a counter, capped at a thousand points — through the exec-tool
//! surface, over the daemon's real metrics store (`#bounds` 12/13).

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};
use support::{
    a_host_recording_metrics, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_metrics_store::{MetricsStore, Sample, SeriesKind, StoreConfig};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const LIST_METRIC_SERIES: &str = "ListMetricSeries";
const QUERY_METRIC: &str = "QueryMetric";

struct World {
    a: Host,
    store: Arc<MetricsStore>,
    _store_dir: tempfile::TempDir,
    main: String,
    child: String,
}

async fn a_world() -> World {
    let store_dir = tempfile::tempdir().expect("tempdir");
    let store = Arc::new(
        MetricsStore::open(
            Arc::new(tddy_fs::DiskFs),
            store_dir.path(),
            StoreConfig { retention_days: 7 },
            SystemTime::now(),
        )
        .expect("the store opens"),
    );
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host_recording_metrics(HOST_A, &peers, Arc::clone(&store));
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    let child = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    World {
        a,
        store,
        _store_dir: store_dir,
        main,
        child,
    }
}

fn a_sample(name: &str, kind: SeriesKind, value: f64) -> Sample {
    Sample {
        name: name.to_string(),
        labels: BTreeMap::new(),
        kind,
        unit: "count".to_string(),
        value,
    }
}

fn minutes_ago(minutes: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(minutes * 60)
}

impl World {
    /// Resident memory once a minute for the last `minutes` minutes, and an RPC counter rising by
    /// 600 a minute alongside it.
    fn has_recorded_for(&self, minutes: u64) {
        for m in (1..=minutes).rev() {
            let elapsed = (minutes - m) as f64;
            self.store
                .record(
                    minutes_ago(m),
                    &[
                        a_sample(
                            "process_resident_memory_bytes",
                            SeriesKind::Gauge,
                            100.0 + elapsed,
                        ),
                        a_sample(
                            "tddy_rpc_requests_total",
                            SeriesKind::Counter,
                            elapsed * 600.0,
                        ),
                    ],
                )
                .expect("recorded");
        }
    }

    async fn call_as(&self, caller: &str, tool: &str, args: Value) -> ExecuteToolResponse {
        self.served_as(caller, tool, args)
            .await
            .expect("the exec-tool call is served")
    }

    /// The call as served, or the status it was refused with before any tool ran.
    async fn served_as(
        &self,
        caller: &str,
        tool: &str,
        args: Value,
    ) -> Result<ExecuteToolResponse, tddy_rpc::Status> {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: caller.to_string(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .map(tddy_rpc::Response::into_inner)
    }

    async fn answered(&self, tool: &str, args: Value) -> Value {
        let answer = self.call_as(&self.main, tool, args).await;
        assert!(
            !answer.is_error,
            "{tool} was refused: {}",
            answer.error_message
        );
        serde_json::from_str(&answer.result_json).expect("the answer is JSON")
    }
}

fn point_values(answer: &Value) -> Vec<f64> {
    answer["points"]
        .as_array()
        .expect("the answer has points")
        .iter()
        .map(|p| p["value"].as_f64().expect("a point has a value"))
        .collect()
}

#[tokio::test]
async fn an_orchestrator_lists_the_series_recorded_in_the_last_hour() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.has_recorded_for(30);

    // When
    let answer = world
        .answered(LIST_METRIC_SERIES, json!({ "from": "-1h" }))
        .await;

    // Then
    let names: Vec<&str> = answer["series"]
        .as_array()
        .expect("the answer lists series")
        .iter()
        .filter_map(|s| s["name"].as_str())
        .collect();
    assert_eq!(
        names,
        vec!["process_resident_memory_bytes", "tddy_rpc_requests_total"]
    );
}

#[tokio::test]
async fn an_orchestrator_queries_resident_memory_over_an_hour_in_five_minute_steps() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.has_recorded_for(60);

    // When
    let answer = world
        .answered(
            QUERY_METRIC,
            json!({ "series": "process_resident_memory_bytes", "from": "-1h", "step_secs": 300, "aggregate": "max" }),
        )
        .await;

    // Then — at most twelve or thirteen steps, rising
    let values = point_values(&answer);
    assert!(
        (12..=13).contains(&values.len()) && values.windows(2).all(|w| w[0] <= w[1]),
        "{values:?}"
    );
}

#[tokio::test]
async fn rate_over_a_counter_series_returns_per_second_increases() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a counter rising by 600 a minute
    let world = a_world().await;
    world.has_recorded_for(30);

    // When
    let answer = world
        .answered(
            QUERY_METRIC,
            json!({ "series": "tddy_rpc_requests_total", "from": "-25m", "step_secs": 300, "aggregate": "rate" }),
        )
        .await;

    // Then
    let values = point_values(&answer);
    assert!(
        !values.is_empty() && values.iter().all(|v| (*v - 10.0).abs() < 0.01),
        "{values:?}"
    );
}

#[tokio::test]
async fn an_unknown_series_is_refused_naming_it() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.has_recorded_for(5);

    // When
    let refused = world
        .call_as(
            &world.main,
            QUERY_METRIC,
            json!({ "series": "no_such_series", "from": "-1h" }),
        )
        .await;

    // Then
    assert!(
        refused.is_error && refused.error_message.contains("no_such_series"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn rate_over_a_gauge_is_refused_naming_the_kind() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a gauge series (resident memory) and a counter alongside it
    let world = a_world().await;
    world.has_recorded_for(5);

    // When rate is asked of the gauge
    let refused = world
        .call_as(
            &world.main,
            QUERY_METRIC,
            json!({ "series": "process_resident_memory_bytes", "from": "-5m", "aggregate": "rate" }),
        )
        .await;

    // Then — the store names the kind the series has
    assert!(
        refused.is_error && refused.error_message.contains("is a gauge"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn an_answer_over_a_thousand_points_is_capped_and_says_so() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given twenty hours of minute samples
    let world = a_world().await;
    world.has_recorded_for(20 * 60);

    // When every sample of the last day is asked for
    let answer = world
        .answered(
            QUERY_METRIC,
            json!({ "series": "process_resident_memory_bytes", "from": "-1d" }),
        )
        .await;

    // Then
    assert_eq!(
        (point_values(&answer).len(), answer["truncated"].as_bool()),
        (1_000, Some(true))
    );
}

#[tokio::test]
async fn an_ordinary_session_is_refused_the_metrics_tools() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.has_recorded_for(5);

    // When a session that is no orchestrator asks
    let served = world
        .served_as(&world.child, LIST_METRIC_SERIES, json!({}))
        .await;

    // Then — refused by the role gate before any tool runs, or by the tool
    assert!(
        served.as_ref().map_or(true, |answer| answer.is_error),
        "an ordinary session read the metrics: {served:?}"
    );
}
