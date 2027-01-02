//! A delete gives the session's main agent its SIGTERM grace, through a termination task, before
//! anything the session holds is cancelled (`#hard-stop` 1/5). Today a delete cancels the main's PTY
//! task, which sends SIGTERM and SIGKILL back to back: no agent gets to shut down.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md

use tddy_agent_launch::terminate_task::{termination_outcome, TerminationOutcome};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    DeleteSessionRequest, SessionService as SessionServiceTrait, Signal, SignalSessionRequest,
    StopOutcome,
};
use tddy_session_lifecycle::test_util::{
    test_config, test_service_with_config, StandInTemperament, TestDaemon, TEST_TOKEN,
};

const SESSION: &str = "hard-stop-session";

/// A daemon whose grace is `grace_secs`, holding a recorded session `SESSION`.
fn a_daemon_with_a_grace_of(grace_secs: u64) -> (tempfile::TempDir, TestDaemon) {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_dir = unified_session_dir_path(&sessions_base, SESSION);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_session_yaml(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &a_session_metadata()
            .with_session_id(SESSION)
            .without_pid()
            .build(),
    );
    let mut config = test_config(tddy_fs_testing::disk_fs());
    config.session_stop.grace_secs = grace_secs;
    (
        temp,
        test_service_with_config(
            tddy_fs_testing::disk_fs(),
            sessions_base,
            config,
            tddy_session_lifecycle_testing::a_host_assembly(),
        ),
    )
}

#[tokio::test]
async fn signal_session_sigterm_answers_the_termination_task_once_the_agent_is_killed() {
    // Given a session whose agent ignores SIGTERM, on a daemon whose grace is one second
    let (_temp, daemon) = a_daemon_with_a_grace_of(1);
    let agent = daemon
        .holds_a_main_agent_that(SESSION, StandInTemperament::IgnoresSigterm)
        .await;

    // When the web's Terminate sends SIGTERM
    let response = daemon
        .signal_session(Request::direct(SignalSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
            signal: Signal::Sigterm as i32,
            control_token: String::new(),
        }))
        .await
        .expect("the stop is answered")
        .into_inner();

    // Then it answers, once the agent is gone, with the task it ran as
    assert_eq!(response.outcome(), StopOutcome::KilledAfterGrace);
    assert!(!response.task_id.is_empty());
    assert!(!agent.is_running());
}

#[tokio::test]
async fn delete_gives_the_main_its_grace_before_anything_is_cancelled() {
    // Given a running session whose agent exits on SIGTERM
    let (_temp, daemon) = a_daemon_with_a_grace_of(5);
    let agent = daemon.holds_a_main_agent(SESSION).await;

    // When the session is deleted
    daemon
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: SESSION.to_string(),
        }))
        .await
        .expect("the delete succeeds");

    // Then its main was ended by a terminate_session task labelled as a delete, and that task saw
    // the agent exit on its SIGTERM — it was not killed by a cancel first
    let task = daemon
        .connection()
        .task_registry()
        .list()
        .await
        .into_iter()
        .find(|task| task.kind == "terminate_session" && task.session_id == SESSION)
        .expect("the delete ended its main through a terminate_session task");
    assert_eq!(task.labels().get("stop_cause"), Some("delete"));
    assert_eq!(agent.signal_received().await.as_deref(), Some("TERM"));
    let outcome = termination_outcome(&task).await;
    assert!(
        matches!(outcome, Ok(TerminationOutcome::ExitedOnSigterm { .. })),
        "{outcome:?}"
    );
}
