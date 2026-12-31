//! The sampler records the daemon's Prometheus counters into the store, so an orchestrator can read
//! RPC rates and LiveKit churn over a week.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_metrics::{listeners, DaemonMetrics, JoinResult, LiveKitRoomKind, RpcCall};
use tddy_metrics_store::api::TimeRange;
use tddy_metrics_store::{DaemonMetricsSource, MetricsSampler, MetricsStore, StoreConfig};

/// 2026-12-04T12:00:00Z.
fn noon() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_342_400 + 12 * 3600)
}

#[test]
fn a_sampler_tick_records_rpc_and_livekit_counters_into_the_store() {
    // Given a registry that counted one RPC and one failed join
    let metrics = Arc::new(DaemonMetrics::new("1.2.3"));
    metrics.rpc_completed(
        &RpcCall {
            service: "session.SessionService",
            method: "ListSessions",
            listener: listeners::DESKTOP,
            code: "ok",
        },
        Duration::from_millis(2),
    );
    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Arc::new(
        MetricsStore::open(
            Arc::new(tddy_fs_testing::DiskFs),
            dir.path(),
            StoreConfig { retention_days: 7 },
            noon(),
        )
        .expect("the store opens"),
    );
    let sampler = MetricsSampler::new(
        Arc::clone(&store),
        vec![Arc::new(DaemonMetricsSource::new(metrics))],
    );

    // When
    sampler.tick(noon()).expect("a tick");

    // Then
    let mut names: Vec<String> = store
        .list_series(TimeRange {
            from: noon() - Duration::from_secs(60),
            to: noon() + Duration::from_secs(60),
        })
        .expect("listed")
        .into_iter()
        .map(|s| s.name)
        .collect();
    names.sort();
    names.dedup();
    for expected in ["tddy_livekit_joins_total", "tddy_rpc_requests_total"] {
        assert!(
            names.contains(&expected.to_string()),
            "missing {expected} in {names:?}"
        );
    }
}
