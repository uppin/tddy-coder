//! Acceptance: a session's `became_idle` / `became_active` transitions are kept in its project's
//! notification log, are the watch kinds of the same names, and never reach the operator
//! (`#automations` 1/4).
//!
//! The path under test is the real log registered on a real bus over a real data directory: the
//! transition is published as the `ReportSessionStatus` handler publishes it, and the assertions
//! read the log back as a watch reads it (`records_after`) and as the operator's
//! `ReadProjectNotifications` reads it (`read`).
//!
//! PRD: docs/ft/daemon/project-concept.md § Session idle and active events

mod project_notification_log_support;

use pretty_assertions::assert_eq;
use project_notification_log_support::{a_log_over, write_session};
use rstest::rstest;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity::api::project_notifications::ProjectNotificationScope;
use tddy_session_activity::api::session_watches::WatchKind;

const PROJECT: &str = "project-a";
const ADA: &str = "ada";
const MAIN: &str = "01900000-0000-7000-8000-AABB00000801";
const CHILD: &str = "01900000-0000-7000-8000-AABB00000802";

/// A transition of `session_id` as the status handler publishes it.
fn a_transition_of(
    session_id: &str,
    source: SessionNotificationSource,
    reported: &str,
) -> SessionNotification {
    SessionNotification {
        session_id: session_id.to_string(),
        os_user: ADA.to_string(),
        label: "fix-login".to_string(),
        kind: SessionNotificationKind::Activity,
        source,
        text: String::new(),
        agent: None,
        question: None,
        at_unix_ms: 1_796_000_000_000,
        ended: None,
        activity_status: Some(reported.to_string()),
        message: None,
        activity: None,
        captured: None,
        passphrase: None,
    }
}

/// What main, as `ada`, may read as an operator-facing notification: the project bar its own session.
fn mains_operator_scope() -> ProjectNotificationScope {
    ProjectNotificationScope {
        project_id: PROJECT.to_string(),
        os_user: ADA.to_string(),
        exclude_session_id: MAIN.to_string(),
        started_by: None,
    }
}

#[rstest]
#[case::idle("became_idle", WatchKind::BecameIdle)]
#[case::active("became_active", WatchKind::BecameActive)]
fn the_two_transition_kinds_are_watch_kinds(#[case] name: &str, #[case] expected: WatchKind) {
    // When
    let kind = WatchKind::parse(name);

    // Then
    assert_eq!(kind, Some(expected));
    assert!(
        WatchKind::ALL.contains(&expected),
        "{name} is listed among every kind"
    );
}

#[tokio::test]
async fn a_childs_transitions_are_kept_in_the_project_log_as_their_kinds() {
    // Given
    let data_dir = tempfile::tempdir().expect("a temporary data dir");
    write_session(data_dir.path(), ADA, MAIN, PROJECT);
    write_session(data_dir.path(), ADA, CHILD, PROJECT);
    let (log, bus) = a_log_over(data_dir.path());

    // When
    bus.publish(a_transition_of(
        CHILD,
        SessionNotificationSource::BecameActive,
        "Running",
    ))
    .await;
    bus.publish(a_transition_of(
        CHILD,
        SessionNotificationSource::BecameIdle,
        "Done",
    ))
    .await;

    // Then
    let (records, lost) = log.records_after(PROJECT, ADA, 0);
    let kinds: Vec<Option<WatchKind>> = records.iter().map(WatchKind::of).collect();
    assert_eq!(
        kinds,
        vec![Some(WatchKind::BecameActive), Some(WatchKind::BecameIdle)]
    );
    assert_eq!(lost, 0);
}

#[tokio::test]
async fn transition_records_do_not_reach_the_operator() {
    // Given
    let data_dir = tempfile::tempdir().expect("a temporary data dir");
    write_session(data_dir.path(), ADA, MAIN, PROJECT);
    write_session(data_dir.path(), ADA, CHILD, PROJECT);
    let (log, bus) = a_log_over(data_dir.path());
    bus.publish(a_transition_of(
        CHILD,
        SessionNotificationSource::BecameIdle,
        "Done",
    ))
    .await;

    // When
    let read = log
        .read(&mains_operator_scope(), "", None)
        .expect("the operator's read is answered");

    // Then
    assert_eq!(
        read.page.items.len(),
        0,
        "a transition is not an operator notification"
    );
}

#[rstest]
#[case::idle(SessionNotificationSource::BecameIdle)]
#[case::active(SessionNotificationSource::BecameActive)]
fn a_transition_source_does_not_reach_the_operator(#[case] source: SessionNotificationSource) {
    // When
    let reaches = source.reaches_the_operator();

    // Then
    assert!(!reaches, "{source:?} is machine signal, not attention");
}

#[test]
fn an_activity_status_still_reaches_the_operator() {
    // When
    let reaches = SessionNotificationSource::ActivityStatus.reaches_the_operator();

    // Then
    assert!(reaches);
}
