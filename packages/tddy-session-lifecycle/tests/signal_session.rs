//! Integration tests for SignalSession RPC.
//!
//! These tests verify that the SignalSession method on DaemonSessionHost
//! correctly sends OS signals to session processes, rejects dead PIDs, and
//! enforces authentication.
//!
//! Expected to fail (red phase): the SignalSession RPC, Signal enum,
//! SignalSessionRequest, and SignalSessionResponse types do not exist yet.

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    SessionService as SessionServiceTrait, Signal, SignalSessionRequest, StopOutcome,
};
use tddy_session_lifecycle::test_util::{test_service, TEST_TOKEN};

/// Acceptance: SignalSession sends SIGINT to the session's process.
#[tokio::test]
async fn signal_session_sends_sigint_to_pid() {
    // Given a session whose main agent the daemon holds
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_dir = unified_session_dir_path(&sessions_base, "test-session");
    std::fs::create_dir_all(&session_dir).unwrap();
    let metadata = a_session_metadata()
        .with_session_id("test-session")
        .without_pid()
        .build();
    write_session_yaml(&tddy_fs_testing::DiskFs, &session_dir, &metadata);
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    let main = service.holds_a_main_agent("test-session").await;

    // When
    let response = service
        .signal_session(Request::direct(SignalSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: "test-session".to_string(),
            signal: Signal::Sigint as i32,
            control_token: String::new(),
        }))
        .await
        .unwrap();

    // Then the main agent received the interrupt
    assert!(
        response.into_inner().ok,
        "signal_session must return ok=true"
    );
    assert_eq!(main.signal_received().await.as_deref(), Some("INT"));
}

/// Acceptance: SignalSession answers ALREADY_GONE for a dead PID (#hard-stop 1/5: every
/// stop runs as a `terminate_session` task, and a stop that finds nothing running answers
/// that it is already gone instead of failing).
#[tokio::test]
async fn signal_session_answers_already_gone_for_dead_pid() {
    // Given
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    let _ = child.wait();

    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_dir = unified_session_dir_path(&sessions_base, "dead-session");
    std::fs::create_dir_all(&session_dir).unwrap();
    let metadata = a_session_metadata()
        .with_session_id("dead-session")
        .with_pid(pid)
        .build();
    write_session_yaml(&tddy_fs_testing::DiskFs, &session_dir, &metadata);
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );

    // When
    let result = service
        .signal_session(Request::direct(SignalSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: "dead-session".to_string(),
            signal: Signal::Sigterm as i32,
            control_token: String::new(),
        }))
        .await;

    // Then the stop answers that the agent is already gone, with no task
    let response = result.expect("a stop past its agent answers ALREADY_GONE");
    let inner = response.into_inner();
    assert!(inner.ok, "an already-gone stop still answers ok");
    assert_eq!(inner.task_id, "", "no termination task ran");
    assert_eq!(
        inner.outcome,
        StopOutcome::AlreadyGone as i32,
        "a dead PID answers ALREADY_GONE"
    );
}

/// Acceptance: SignalSession rejects unauthenticated requests.
#[tokio::test]
async fn signal_session_rejects_unauthenticated_request() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().join("sessions");
    std::fs::create_dir_all(&sessions_base).unwrap();
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions_base,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );

    // When
    let result = service
        .signal_session(Request::direct(SignalSessionRequest {
            session_token: "invalid-token".to_string(),
            session_id: "any-session".to_string(),
            signal: Signal::Sigint as i32,
            control_token: String::new(),
        }))
        .await;

    // Then
    assert!(result.is_err(), "should reject unauthenticated request");
    assert_eq!(
        result.unwrap_err().code,
        tddy_rpc::Code::Unauthenticated,
        "invalid token must yield unauthenticated status"
    );
}
