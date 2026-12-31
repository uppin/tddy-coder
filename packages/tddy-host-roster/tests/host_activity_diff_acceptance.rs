//! The `host` events between two roster views: a deadline moving later / appearing / disappearing,
//! power reaching running / stopped once, an outage told once after the debounce, and the text a
//! watcher reads.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md

use pretty_assertions::assert_eq;
use tddy_host_roster::activity::events::diff_roster_views;
use tddy_host_roster::activity::events::host_event_text;
use tddy_host_roster::activity::events::HostEvent;
use tddy_host_roster::activity::events::HostRef;
use tddy_host_roster::activity::events::UnreachableDebounce;
use tddy_host_roster::activity::events::DEFAULT_UNREACHABLE_DEBOUNCE_MS;
use tddy_host_roster_api::api::roster_values::{
    DiskReading, Reachability, RosterEntry, RosterHostKind, RosterHostView, RosterOrigin,
};
use tddy_host_service_api::api::host_lifecycle::{
    HostLifecycleCapabilities, HostLifecycleState, HostPower,
};

const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const T0: u64 = 1_796_400_000_000;
/// 17:30 and 18:30 UTC on 2026-12-04.
const AT_1730: u64 = 1_796_405_400_000;
const AT_1830: u64 = 1_796_409_000_000;

fn the_devbox() -> HostRef {
    HostRef {
        host_id: DEVBOX.to_string(),
        label: "devbox (work)".to_string(),
        kind: "coder".to_string(),
    }
}

fn a_view(
    power: HostPower,
    shutdown_at: Option<u64>,
    reachability: Reachability,
) -> RosterHostView {
    RosterHostView {
        entry: RosterEntry {
            host_id: DEVBOX.to_string(),
            label: "devbox (work)".to_string(),
            kind: RosterHostKind::Coder,
            origin: RosterOrigin::Auto {
                via_sessions: vec!["child-a".to_string()],
            },
        },
        reachability,
        lifecycle: Some(HostLifecycleState {
            host_id: DEVBOX.to_string(),
            power,
            shutdown_at_unix_ms: shutdown_at,
            capabilities: HostLifecycleCapabilities::START_STOP,
            observed_unix_ms: T0,
        }),
        running_task: None,
        disk: DiskReading::NotMeasured,
    }
}

fn diff(previous: RosterHostView, current: RosterHostView) -> Vec<HostEvent> {
    diff_roster_views(
        &[previous],
        &[current],
        T0,
        &mut UnreachableDebounce::new(DEFAULT_UNREACHABLE_DEBOUNCE_MS),
    )
}

#[test]
fn a_deadline_moving_later_emits_one_shutdown_extended_with_the_old_and_new_times() {
    // When
    let events = diff(
        a_view(HostPower::Running, Some(AT_1730), Reachability::Reachable),
        a_view(HostPower::Running, Some(AT_1830), Reachability::Reachable),
    );

    // Then
    assert_eq!(
        events,
        vec![HostEvent::ShutdownExtended {
            host: the_devbox(),
            at_unix_ms: AT_1830,
            previous_unix_ms: AT_1730
        }]
    );
    assert_eq!(
        host_event_text(&events[0]),
        "host devbox (work) (coder) shutdown extended to 18:30 (was 17:30)"
    );
}

#[test]
fn a_deadline_appearing_emits_shutdown_scheduled_and_disappearing_emits_shutdown_cancelled() {
    // When
    let appeared = diff(
        a_view(HostPower::Running, None, Reachability::Reachable),
        a_view(HostPower::Running, Some(AT_1830), Reachability::Reachable),
    );
    let disappeared = diff(
        a_view(HostPower::Running, Some(AT_1830), Reachability::Reachable),
        a_view(HostPower::Running, None, Reachability::Reachable),
    );

    // Then
    assert_eq!(
        appeared,
        vec![HostEvent::ShutdownScheduled {
            host: the_devbox(),
            at_unix_ms: AT_1830,
            previous_unix_ms: None
        }]
    );
    assert_eq!(
        disappeared,
        vec![HostEvent::ShutdownCancelled {
            host: the_devbox(),
            previous_unix_ms: AT_1830
        }]
    );
}

#[test]
fn reaching_running_and_stopped_emits_started_and_stopped_once_each() {
    // When — stopped → starting → running → running → stopping → stopped
    let views = [
        a_view(HostPower::Stopped, None, Reachability::Reachable),
        a_view(HostPower::Starting, None, Reachability::Reachable),
        a_view(HostPower::Running, None, Reachability::Reachable),
        a_view(HostPower::Running, None, Reachability::Reachable),
        a_view(HostPower::Stopping, None, Reachability::Reachable),
        a_view(HostPower::Stopped, None, Reachability::Reachable),
    ];
    let mut debounce = UnreachableDebounce::new(DEFAULT_UNREACHABLE_DEBOUNCE_MS);
    let events: Vec<HostEvent> = views
        .windows(2)
        .flat_map(|pair| diff_roster_views(&pair[..1], &pair[1..], T0, &mut debounce))
        .collect();

    // Then
    assert_eq!(
        events,
        vec![
            HostEvent::Started { host: the_devbox() },
            HostEvent::Stopped { host: the_devbox() }
        ]
    );
}

#[test]
fn a_host_failing_its_probe_past_the_debounce_emits_one_unreachable_with_the_reason() {
    // Given
    let reachable = a_view(HostPower::Running, None, Reachability::Reachable);
    let gone = a_view(
        HostPower::Running,
        None,
        Reachability::Unreachable("did not answer within 15 s".to_string()),
    );
    let mut debounce = UnreachableDebounce::new(DEFAULT_UNREACHABLE_DEBOUNCE_MS);

    // When — first seen unreachable, then still unreachable 10 s, 20 s and 30 s later
    let first = diff_roster_views(
        std::slice::from_ref(&reachable),
        std::slice::from_ref(&gone),
        T0,
        &mut debounce,
    );
    let at_10s = diff_roster_views(
        std::slice::from_ref(&gone),
        std::slice::from_ref(&gone),
        T0 + 10_000,
        &mut debounce,
    );
    let at_20s = diff_roster_views(
        std::slice::from_ref(&gone),
        std::slice::from_ref(&gone),
        T0 + 20_000,
        &mut debounce,
    );
    let at_30s = diff_roster_views(
        std::slice::from_ref(&gone),
        std::slice::from_ref(&gone),
        T0 + 30_000,
        &mut debounce,
    );

    // Then
    assert!(first.is_empty() && at_10s.is_empty(), "inside the debounce");
    assert_eq!(
        at_20s,
        vec![HostEvent::Unreachable {
            host: the_devbox(),
            reason: "did not answer within 15 s".to_string()
        }]
    );
    assert!(at_30s.is_empty(), "told once per outage");
}
