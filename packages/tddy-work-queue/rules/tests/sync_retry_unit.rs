//! Retrying a batch for a queue's host, and announcing a failing route (`#queue-truth` 4/12).

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_work_queue_rules::sync_retry::{retry_delay, HealthChange, RouteHealth, FAILURE_WINDOW};

const START: u64 = 1_798_800_000_000;

#[test]
fn retries_back_off_from_one_second_to_a_minute() {
    assert_eq!(
        (1..=9).map(retry_delay).collect::<Vec<_>>(),
        [1, 2, 4, 8, 16, 32, 60, 60, 60].map(Duration::from_secs)
    );
}

#[test]
fn a_failing_route_is_announced_once_past_the_window_and_once_on_recovery() {
    // Given
    let mut health = RouteHealth::default();
    let window = FAILURE_WINDOW.as_millis() as u64;

    // When
    let changes = vec![
        health.failed(START),
        health.failed(START + window - 1),
        health.failed(START + window + 1),
        health.failed(START + window + 60_000),
        health.delivered(),
        health.delivered(),
    ];

    // Then
    assert_eq!(
        changes,
        vec![
            None,
            None,
            Some(HealthChange::NowFailing {
                since_unix_ms: START
            }),
            None,
            Some(HealthChange::Recovered),
            None,
        ]
    );
}

#[test]
fn a_route_that_recovers_inside_the_window_announces_nothing() {
    let mut health = RouteHealth::default();

    assert_eq!(
        (health.failed(START), health.delivered()),
        (None, None)
    );
    assert_eq!(health, RouteHealth::default(), "the failure is forgotten");
}
