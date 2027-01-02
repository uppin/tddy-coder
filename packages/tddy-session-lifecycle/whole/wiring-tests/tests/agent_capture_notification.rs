//! A capture taken before a kill raises an AttentionRequired notification naming the capture
//! (`#hard-stop` 2/5), so the operator learns a frozen agent left something to read.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

use std::sync::Arc;

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_daemon_kernel::session_notification::{
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_metrics::OsProcesses;
use tddy_process_capture::OsCapturer;
use tddy_rpc::Request;
use tddy_service::proto::session::{
    SessionService as SessionServiceTrait, Signal, SignalSessionRequest, StopOutcome,
};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_lifecycle::test_util::{
    test_config, test_host_with_config, StandInTemperament, TestDaemon, TEST_TOKEN,
};

const SESSION: &str = "hard-stop-capture-session";

#[tokio::test]
async fn a_captured_agent_raises_an_attention_notification_naming_the_capture() {
    // Given a daemon whose grace is one second, publishing its notifications to a recorder, holding
    // a session whose agent ignores SIGTERM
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
    config.session_stop.grace_secs = 1;
    let recorder = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = SessionNotificationBus::new().with_subscriber(Arc::clone(&recorder));
    let host = Arc::new(
        test_host_with_config(
            tddy_fs_testing::disk_fs(),
            sessions_base,
            config,
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_notification_bus(Arc::new(bus))
        .with_agent_capturer(Arc::new(OsCapturer {
            processes: Arc::new(OsProcesses),
        })),
    );
    host.install_sandbox_rpc_bridge();
    let daemon = TestDaemon::from_arc(host);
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

    // Then the agent was captured and killed, and one AttentionRequired notification of the
    // session names the capture the stop answered
    assert_eq!(response.outcome(), StopOutcome::KilledAfterGrace);
    let captured: Vec<_> = recorder
        .received()
        .into_iter()
        .filter(|n| n.source == SessionNotificationSource::AgentCaptured)
        .collect();
    assert_eq!(captured.len(), 1, "{captured:?}");
    let notification = &captured[0];
    assert_eq!(notification.session_id, SESSION);
    assert_eq!(
        notification.kind,
        SessionNotificationKind::AttentionRequired
    );
    let notice = notification
        .captured
        .as_ref()
        .expect("the notification carries the capture");
    assert_eq!(notice.pid, agent.pid);
    assert_eq!(notice.trigger, "stop-grace-expired");
    assert_eq!(notice.path.display().to_string(), response.capture_path);
    assert!(notice.path.join("summary.json").is_file());
}
