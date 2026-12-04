//! The daemon counts its LiveKit connection churn and its RPC traffic on every serving path — the
//! numbers the 2026-12-04 Desktop incident could only be recovered from by grepping logs.

use std::time::Duration;

use tddy_metrics::{
    listeners, DaemonMetrics, JoinResult, LiveKitRoomKind, MetricSample, ReconnectPhase, RpcCall,
};

/// The value of the sample line of `family` whose labels include every `label="value"` given.
fn the_count(metrics: &DaemonMetrics, family: &str, labels: &[(&str, &str)]) -> Option<String> {
    metrics
        .encode()
        .lines()
        .find(|l| {
            l.starts_with(&format!("{family}{{"))
                && labels
                    .iter()
                    .all(|(k, v)| l.contains(&format!("{k}=\"{v}\"")))
        })
        .and_then(|l| l.rsplit(' ').next())
        .map(str::to_string)
}

fn a_call(listener: &str) -> RpcCall<'_> {
    RpcCall {
        service: "session.SessionService",
        method: "ListSessions",
        listener,
        code: "ok",
    }
}

#[test]
fn a_reconnect_cycle_counts_reconnecting_and_reconnected_once_each() {
    // Given
    let metrics = DaemonMetrics::new("1.2.3");

    // When the common room drops and comes back
    metrics.livekit_reconnect(LiveKitRoomKind::Common, ReconnectPhase::Reconnecting);
    metrics.livekit_reconnect(LiveKitRoomKind::Common, ReconnectPhase::Reconnected);

    // Then
    assert_eq!(
        [
            the_count(
                &metrics,
                "tddy_livekit_reconnects_total",
                &[("room", "common"), ("phase", "reconnecting")]
            ),
            the_count(
                &metrics,
                "tddy_livekit_reconnects_total",
                &[("room", "common"), ("phase", "reconnected")]
            ),
        ],
        [Some("1".to_string()), Some("1".to_string())]
    );
}

#[test]
fn a_failed_and_a_successful_join_count_under_their_results() {
    // Given
    let metrics = DaemonMetrics::new("1.2.3");

    // When
    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Joined);

    // Then
    assert_eq!(
        [
            the_count(
                &metrics,
                "tddy_livekit_joins_total",
                &[("room", "common"), ("result", "failed")]
            ),
            the_count(
                &metrics,
                "tddy_livekit_joins_total",
                &[("room", "common"), ("result", "joined")]
            ),
        ],
        [Some("2".to_string()), Some("1".to_string())]
    );
}

#[test]
fn publish_failures_and_set_metadata_timeouts_are_counted() {
    // Given
    let metrics = DaemonMetrics::new("1.2.3");

    // When
    metrics.livekit_publish_failed("session.agents");
    metrics.livekit_set_metadata_timed_out(LiveKitRoomKind::Common);

    // Then
    assert_eq!(
        [
            the_count(
                &metrics,
                "tddy_livekit_publish_failures_total",
                &[("topic", "session.agents")]
            ),
            the_count(
                &metrics,
                "tddy_livekit_set_metadata_timeouts_total",
                &[("room", "common")]
            ),
        ],
        [Some("1".to_string()), Some("1".to_string())]
    );
}

#[test]
fn rpc_calls_are_counted_per_listener() {
    // Given
    let metrics = DaemonMetrics::new("1.2.3");

    // When one call arrives through Desktop and two over the local socket
    metrics.rpc_completed(&a_call(listeners::DESKTOP), Duration::from_millis(3));
    metrics.rpc_completed(&a_call(listeners::LOCAL_SOCKET), Duration::from_millis(3));
    metrics.rpc_completed(&a_call(listeners::LOCAL_SOCKET), Duration::from_millis(3));

    // Then
    assert_eq!(
        [
            the_count(
                &metrics,
                "tddy_rpc_requests_total",
                &[("listener", "desktop")]
            ),
            the_count(
                &metrics,
                "tddy_rpc_requests_total",
                &[("listener", "local")]
            ),
        ],
        [Some("1".to_string()), Some("2".to_string())]
    );
}

#[test]
fn the_snapshot_holds_every_counter_with_its_labels() {
    // Given
    let metrics = DaemonMetrics::new("1.2.3");
    metrics.livekit_join(LiveKitRoomKind::Session, JoinResult::Failed);

    // When
    let samples = metrics.samples();

    // Then
    assert!(
        samples.contains(&MetricSample {
            name: "tddy_livekit_joins_total".to_string(),
            labels: vec![
                ("room".to_string(), "session".to_string()),
                ("result".to_string(), "failed".to_string()),
            ],
            value: 1.0,
            counter: true,
        }),
        "{samples:?}"
    );
}
