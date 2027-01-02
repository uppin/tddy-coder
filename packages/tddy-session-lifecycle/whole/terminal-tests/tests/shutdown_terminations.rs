//! A daemon shutdown ends every agent that dies with it through a `terminate_session` task — its
//! SIGTERM, its grace, then SIGKILL — and waits for them all before anything else is stopped
//! (`#hard-stop` 3/5). Today the shutdown cancels each PTY task, which sends SIGTERM and SIGKILL back
//! to back: no agent gets to finish its SIGTERM handler. tmux-run agents keep running.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-shutdown-tasks.md

#[path = "../../../tests/support/mod.rs"]
mod support;
#[path = "../../../tests/tmux_agent_support/mod.rs"]
mod tmux_agent_support;

use std::sync::Arc;
use std::time::Duration;

use tddy_agent_launch::terminate_task::{termination_outcome, TerminationOutcome};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_session_lifecycle::test_util::{
    test_config, test_service_with_config, StandInTemperament, TestDaemon,
};
use tddy_task_api::api::TaskHandle;
use tmux_agent_support::{a_daemon_with_a_private_tmux, a_process_is_alive};

/// Record `session_id` in `sessions_base`, as a started session is.
fn a_recorded_session(sessions_base: &std::path::Path, session_id: &str) {
    let session_dir = unified_session_dir_path(sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_session_yaml(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &a_session_metadata()
            .with_session_id(session_id)
            .without_pid()
            .build(),
    );
}

/// A daemon whose grace is `grace_secs`, holding the recorded sessions `session_ids`.
fn a_daemon_with_a_grace_of(
    grace_secs: u64,
    session_ids: &[&str],
) -> (tempfile::TempDir, TestDaemon) {
    let temp = tempfile::tempdir().unwrap();
    for session_id in session_ids {
        a_recorded_session(temp.path(), session_id);
    }
    let mut config = test_config(tddy_fs_testing::disk_fs());
    config.session_stop.grace_secs = grace_secs;
    let daemon = test_service_with_config(
        tddy_fs_testing::disk_fs(),
        temp.path().to_path_buf(),
        config,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    (temp, daemon)
}

/// The `terminate_session` tasks the daemon ran for `session_id`.
async fn terminations_of(daemon: &TestDaemon, session_id: &str) -> Vec<Arc<TaskHandle>> {
    daemon
        .connection()
        .task_registry()
        .list()
        .await
        .into_iter()
        .filter(|task| task.kind == "terminate_session" && task.session_id == session_id)
        .collect()
}

#[tokio::test]
async fn shutdown_lets_an_agent_finish_its_sigterm_handler_before_anything_is_killed() {
    // Given an agent whose SIGTERM handler holds until the test releases it, on a daemon whose
    // grace is ten seconds
    let (_temp, daemon) = a_daemon_with_a_grace_of(10, &["saver"]);
    let agent = daemon
        .holds_a_main_agent_that(
            "saver",
            StandInTemperament::FinishesItsSigtermHandlerWhenReleased,
        )
        .await;

    // When the daemon shuts down
    let shutting_down = {
        let daemon = daemon.clone();
        tokio::spawn(async move { daemon.connection().shut_down_children().await })
    };

    // Then the agent got its SIGTERM, and while its handler runs the shutdown waits for it
    assert_eq!(agent.signal_received().await.as_deref(), Some("TERM"));
    assert!(
        agent.is_running(),
        "the agent was killed in its SIGTERM handler"
    );
    assert!(
        !shutting_down.is_finished(),
        "the shutdown did not wait for the agent"
    );

    // And once released, the handler runs to its end and the shutdown completes
    agent.release_its_sigterm_handler();
    tokio::time::timeout(Duration::from_secs(10), shutting_down)
        .await
        .expect("the shutdown ends once its agent has")
        .expect("the shutdown task");
    assert!(agent.finished_its_sigterm_handler());
}

#[tokio::test]
async fn shutdown_kills_an_agent_that_ignores_sigterm_once_the_grace_has_passed() {
    // Given an agent that ignores SIGTERM, on a daemon whose grace is one second
    let (_temp, daemon) = a_daemon_with_a_grace_of(1, &["frozen"]);
    let agent = daemon
        .holds_a_main_agent_that("frozen", StandInTemperament::IgnoresSigterm)
        .await;

    // When the daemon shuts down
    daemon.connection().shut_down_children().await;

    // Then the agent was killed by its shutdown termination, once the grace had passed
    assert!(!agent.is_running());
    let terminations = terminations_of(&daemon, "frozen").await;
    assert_eq!(
        terminations.len(),
        1,
        "one shutdown termination of the agent"
    );
    let outcome = termination_outcome(&terminations[0])
        .await
        .expect("an outcome");
    assert!(
        matches!(outcome, TerminationOutcome::KilledAfterGrace { .. }),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn shutdown_terminations_are_tasks_labelled_shutdown_and_all_end_before_shutdown_returns() {
    // Given two sessions, one whose agent exits on SIGTERM and one whose agent ignores it
    let (_temp, daemon) = a_daemon_with_a_grace_of(1, &["polite", "frozen"]);
    let _polite = daemon.holds_a_main_agent("polite").await;
    let _frozen = daemon
        .holds_a_main_agent_that("frozen", StandInTemperament::IgnoresSigterm)
        .await;

    // When the daemon shuts down
    daemon.connection().shut_down_children().await;

    // Then each was ended by a termination task labelled as the shutdown's, and both had ended by
    // the time the shutdown returned
    for session_id in ["polite", "frozen"] {
        let terminations = terminations_of(&daemon, session_id).await;
        assert_eq!(terminations.len(), 1, "{session_id}");
        let task = &terminations[0];
        assert_eq!(task.labels().get("stop_cause"), Some("shutdown"));
        assert!(
            task.status().is_terminal(),
            "{session_id}: {:?}",
            task.status()
        );
    }
}

#[tokio::test]
async fn the_shutdown_terminations_report_which_are_still_running() {
    // Given an agent that ignores SIGTERM, on a daemon whose grace is two seconds
    let (_temp, daemon) = a_daemon_with_a_grace_of(2, &["frozen"]);
    let agent = daemon
        .holds_a_main_agent_that("frozen", StandInTemperament::IgnoresSigterm)
        .await;

    // When the shutdown terminations begin
    let terminations = daemon.connection().begin_shutdown_terminations().await;

    // Then its termination is still running while its grace runs, and none is once all have ended
    let remaining: Vec<String> = terminations
        .remaining()
        .iter()
        .map(|task| task.session_id.clone())
        .collect();
    assert_eq!(remaining, ["frozen"]);
    terminations.wait_all().await;
    assert!(terminations.remaining().is_empty());
    assert!(!agent.is_running());
}

#[tokio::test]
#[serial_test::serial]
async fn shutdown_terminates_a_pty_main_and_leaves_a_tmux_run_agent_running() {
    // Given a daemon running a tmux-run session, and holding a PTY main for another
    let tmux_daemon = a_daemon_with_a_private_tmux().await;
    let (tmux_session_id, _name) = tmux_daemon.a_running_tmux_session().await;
    let tmux_agent = tmux_daemon.agent_pid_of(&tmux_session_id);
    a_recorded_session(&tmux_daemon.sessions_base, "pty");
    let daemon = TestDaemon::from_arc(Arc::clone(&tmux_daemon.host));
    let pty_agent = daemon.holds_a_main_agent("pty").await;

    // When the daemon shuts down
    daemon.connection().shut_down_children().await;

    // Then the PTY main was ended through a shutdown termination, and the tmux-run agent was
    // issued none and still runs
    assert_eq!(pty_agent.signal_received().await.as_deref(), Some("TERM"));
    assert_eq!(terminations_of(&daemon, "pty").await.len(), 1);
    assert!(terminations_of(&daemon, &tmux_session_id).await.is_empty());
    assert!(
        a_process_is_alive(tmux_agent),
        "the tmux-run agent survives"
    );
}
