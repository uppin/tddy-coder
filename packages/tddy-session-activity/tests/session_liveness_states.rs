//! A listed session says how live it is (`#live-truth` 3/5): live when the daemon holds its agent,
//! unreachable while a watcher holds it but cannot ask its target, was-live when nothing holds it but
//! its run is recorded running, stopped otherwise.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-07-liveness-states.md

use std::path::Path;

use tddy_changeset_api::api::session_metadata::{
    write_session_metadata_on, InitialToolSessionMetadataOpts, SessionMetadata,
};
use tddy_changeset_format::agent_run_record::{
    record_agent_running_on, AgentRun, AGENT_RUN_RECORD,
};
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_session_activity::session_reader::{list_sessions_in_dir_on, DaemonSessionListing};
use tddy_session_activity_api::api::session_records::SessionLiveness;
use tddy_session_store_api::api::output::SESSIONS_SUBDIR;
use tddy_worktree_service_rules::branch_owner::SessionListing;

const SESSION: &str = "01a25130-9e1e-7c80-ba91-9973c42d9130";

/// A sessions base recording `SESSION`, with its run as `run` leaves it.
fn a_sessions_base_where(run: impl Fn(&Path)) -> tempfile::TempDir {
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join(SESSIONS_SUBDIR).join(SESSION);
    std::fs::create_dir_all(&dir).unwrap();
    write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &dir,
        &SessionMetadata::initial_tool(
            SESSION.to_string(),
            InitialToolSessionMetadataOpts {
                project_id: "proj-1".to_string(),
                ..InitialToolSessionMetadataOpts::default()
            },
        ),
    )
    .unwrap();
    run(&dir);
    base
}

fn nothing_recorded(_: &Path) {}

fn recorded_running(dir: &Path) {
    record_agent_running_on(&tddy_fs_testing::DiskFs, dir).unwrap();
}

fn recorded_ended(dir: &Path) {
    record_agent_running_on(&tddy_fs_testing::DiskFs, dir).unwrap();
    let ended = AgentRun::Ended {
        at: "2026-01-01T00:00:00Z".to_string(),
        outcome: "exit code 0".to_string(),
    };
    std::fs::write(dir.join(AGENT_RUN_RECORD), ended.to_record()).unwrap();
}

/// `SESSION`'s `(liveness, is_active)` as a listing over `live` reads it.
fn listed(base: &Path, live: &LiveSessions) -> (SessionLiveness, bool) {
    let entry = list_sessions_in_dir_on(&tddy_fs_testing::DiskFs, base, live)
        .unwrap()
        .into_iter()
        .find(|entry| entry.session_id == SESSION)
        .expect("the session is listed");
    (entry.liveness, entry.is_active)
}

#[test]
fn a_session_the_daemon_holds_is_live() {
    // Given
    let base = a_sessions_base_where(recorded_running);

    // When
    let read = listed(base.path(), &LiveSessions::of([SESSION]));

    // Then
    assert_eq!(read, (SessionLiveness::Live, true));
}

#[test]
fn a_session_held_while_its_target_cannot_be_asked_is_unreachable_and_not_active() {
    // Given
    let base = a_sessions_base_where(recorded_running);

    // When
    let read = listed(
        base.path(),
        &LiveSessions::none().with_unreachable([SESSION]),
    );

    // Then
    assert_eq!(read, (SessionLiveness::Unreachable, false));
}

#[test]
fn a_session_recorded_running_that_nothing_holds_was_live() {
    // Given
    let base = a_sessions_base_where(recorded_running);

    // When
    let read = listed(base.path(), &LiveSessions::none());

    // Then
    assert_eq!(read, (SessionLiveness::WasLive, false));
}

#[test]
fn a_session_recorded_ended_is_stopped() {
    // Given
    let base = a_sessions_base_where(recorded_ended);

    // When
    let read = listed(base.path(), &LiveSessions::none());

    // Then
    assert_eq!(read, (SessionLiveness::Stopped, false));
}

#[test]
fn a_session_with_no_run_record_is_stopped() {
    // Given
    let base = a_sessions_base_where(nothing_recorded);

    // When
    let read = listed(base.path(), &LiveSessions::none());

    // Then
    assert_eq!(read, (SessionLiveness::Stopped, false));
}

#[test]
fn a_branch_claim_of_a_session_held_unreachable_counts_as_possibly_running() {
    // Given a session held while its target cannot be asked
    let base = a_sessions_base_where(recorded_running);
    let listing = DaemonSessionListing::new(
        tddy_fs_testing::disk_fs(),
        LiveSessions::none().with_unreachable([SESSION]),
    );

    // When its branch claim is read, as a start on its branch reads it
    let claims = listing.sessions_under(base.path()).unwrap();

    // Then it claims its branch as an active owner would: its agent may still run
    assert_eq!(
        claims
            .iter()
            .find(|claim| claim.session_id == SESSION)
            .map(|claim| claim.is_active),
        Some(true)
    );
}
