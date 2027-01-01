//! A cross-host watch that could not follow a session's host records the refusal as that
//! session's own `codebase_connection` record — once, until the host answers again — and the log
//! serves it back to the renew that decides what to record next. The log and the two decisions
//! the renew makes, without a host in sight.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity::api::project_notifications::ProjectNotifications;
use tddy_session_activity::codebase_connection::{
    follow_recovery_needed, follow_refusal_needs_recording, unreachable_host_activity,
};
use tddy_session_activity::project_notification_log::ProjectNotificationLog;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

const PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3a";
const SESSION: &str = "01a1fdd8-0000-7000-8000-0000000000c1";
const HOST: &str = "host-b";
const OS_USER: &str = "dev";

fn the_refusal(at_unix_ms: u64) -> SessionNotification {
    unreachable_host_activity(
        SESSION,
        OS_USER,
        "tddy-coder",
        HOST,
        "the relay refused the follow",
        at_unix_ms,
    )
}

fn the_recovery(at_unix_ms: u64) -> SessionNotification {
    SessionNotification {
        session_id: SESSION.to_string(),
        os_user: OS_USER.to_string(),
        label: "tddy-coder".to_string(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::CodebaseConnection,
        text: format!("codebase host {HOST} connected again after 1m 00s"),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        activity: None,
        at_unix_ms,
        captured: None,
        passphrase: None,
    }
}

/// The log and the data directory it was opened on — the directory must outlive every read.
struct ALog {
    log: ProjectNotificationLog,
    _data_dir: tempfile::TempDir,
}

fn an_open_log() -> ALog {
    let data_dir = tempfile::tempdir().expect("the log's data dir");
    let base = data_dir.path().to_path_buf();
    let log = ProjectNotificationLog::open_on(
        tddy_fs_testing::disk_fs(),
        data_dir.path(),
        Arc::new(move |_os_user: &str| Some(base.clone())),
    )
    .expect("the log opens");
    ALog {
        log,
        _data_dir: data_dir,
    }
}

fn the_newest_text(log: &ProjectNotificationLog) -> Option<String> {
    log.newest_codebase_connection_record_for(PROJECT, OS_USER, SESSION, HOST)
        .map(|(text, _)| text)
}

#[test]
fn the_refusal_is_recorded_as_the_watched_sessions_own_codebase_connection_record() {
    let ALog { log, _data_dir } = an_open_log();

    log.record_about_a_session_elsewhere(PROJECT, OS_USER, &the_refusal(7), HOST)
        .expect("the record is written");

    let (text, at) = log
        .newest_codebase_connection_record_for(PROJECT, OS_USER, SESSION, HOST)
        .expect("the record is served back");
    assert_eq!(
        (text.as_str(), at),
        (
            "codebase host host-b disconnected: did not answer: the relay refused the follow",
            7
        )
    );
}

#[test]
fn a_refusal_is_recorded_once_and_again_only_after_a_recovery() {
    assert!(
        follow_refusal_needs_recording(None),
        "no record yet: the refusal is recorded"
    );
    assert!(
        !follow_refusal_needs_recording(Some(
            "codebase host host-b disconnected: did not answer: x",
        )),
        "the refusal is already the newest record: a renew's retry records nothing"
    );
    assert!(
        follow_refusal_needs_recording(Some("codebase host host-b connected again after 1m 00s",)),
        "the host recovered and went away again: the new refusal is recorded"
    );
}

#[test]
fn a_recovery_is_announced_only_after_a_recorded_refusal() {
    assert!(
        follow_recovery_needed(Some("codebase host host-b disconnected: did not answer: x",)),
        "the newest record is the refusal: the follow that succeeds announces the return"
    );
    assert!(
        !follow_recovery_needed(None),
        "nothing was ever refused: a first success announces nothing"
    );
    assert!(
        !follow_recovery_needed(Some("codebase host host-b connected again after 1m 00s",)),
        "the recovery is already the newest record: the next renew records nothing"
    );
}

#[test]
fn a_refusal_and_its_recovery_are_served_in_the_order_they_were_recorded() {
    let ALog { log, _data_dir } = an_open_log();

    log.record_about_a_session_elsewhere(PROJECT, OS_USER, &the_refusal(7), HOST)
        .expect("the refusal is written");
    log.record_about_a_session_elsewhere(PROJECT, OS_USER, &the_recovery(62_000), HOST)
        .expect("the recovery is written");

    assert_eq!(
        the_newest_text(&log).as_deref(),
        Some("codebase host host-b connected again after 1m 00s"),
        "the newest record is the recovery"
    );
    // And the state machine is back where a first refusal was: the host's next refusal — a renew
    // whose follow fails again — is recorded, as test two pins.
    assert!(follow_refusal_needs_recording(
        the_newest_text(&log).as_deref()
    ));
}

fn the_follow() -> CodebaseHostSubscription {
    CodebaseHostSubscription {
        session_id: SESSION.to_string(),
        os_user: OS_USER.to_string(),
        project_id: PROJECT.to_string(),
        label: "tddy-coder".to_string(),
        codebase_host: HOST.to_string(),
    }
}

#[test]
fn a_renews_repeated_refusal_is_recorded_once_through_the_port() {
    // Given
    let ALog { log, _data_dir } = an_open_log();
    let port: &dyn ProjectNotifications = &log;

    // When the follow is refused twice
    for at in [7, 8] {
        port.record_unreachable_follow(PROJECT, &the_follow(), "the relay refused the follow", at)
            .expect("the record is written");
    }

    // Then the newest record is still the first refusal
    let newest = log.newest_codebase_connection_record_for(PROJECT, OS_USER, SESSION, HOST);
    assert_eq!(newest.map(|(_, at)| at), Some(7));
}

#[test]
fn a_recovery_is_recorded_through_the_port_only_after_a_refusal() {
    // Given a follow nothing was ever refused for
    let ALog { log, _data_dir } = an_open_log();
    let port: &dyn ProjectNotifications = &log;
    port.record_follow_recovery(PROJECT, &the_follow(), 7)
        .expect("nothing to write");
    assert_eq!(the_newest_text(&log), None);

    // When it is refused and then succeeds a minute later
    port.record_unreachable_follow(
        PROJECT,
        &the_follow(),
        "the relay refused the follow",
        2_000,
    )
    .expect("the refusal is written");
    port.record_follow_recovery(PROJECT, &the_follow(), 62_000)
        .expect("the recovery is written");

    // Then
    assert_eq!(
        the_newest_text(&log).as_deref(),
        Some("codebase host host-b connected again after 1m 00s")
    );
}
