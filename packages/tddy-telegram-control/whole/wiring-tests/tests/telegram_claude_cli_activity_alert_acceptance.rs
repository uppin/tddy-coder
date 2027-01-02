//! Acceptance tests: Telegram alerts for claude-cli session activity status transitions
//! (PRD: docs/ft/daemon/telegram-notifications.md#claude-code-cli-session-activity-alerts).
//!
//! The full RPC path: `DaemonSessionHost::report_session_status` is called with a valid
//! `hook_token` and a status string. When Telegram is configured and a chat is tracking the
//! session, the watcher fires `on_claude_cli_activity_status_changed`, which sends to the
//! tracked chats.

#[path = "support/in_memory_sender.rs"]
mod in_memory_sender;

use in_memory_sender::InMemoryTelegramSender;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service_interface::proto::activity::{ActivityService as _, ReportSessionStatusRequest};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::session_notifications::{
    OperatorChannelSubscriber, SessionNotificationBus,
};
use tddy_telegram_control::telegram_notifier::TelegramSessionWatcher;
use tddy_telegram_control::telegram_session_subscriber::TelegramDaemonHooks;
use tddy_telegram_control::telegram_tracked_session::{
    SharedTelegramTrackedSessionCoordinator, TelegramTrackedSessionCoordinator,
};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const OS_USER: &str = "testuser";
const TEST_HOOK_TOKEN: &str = "tok-acceptance-test";
const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000001";
const BOUND_CHAT: i64 = 9999_i64;

/// Build a minimal config with Telegram enabled (no real bot token needed for `InMemoryTelegramSender`).
fn test_daemon_config() -> DaemonConfig {
    DaemonConfig {
        telegram: Some(tddy_daemon_kernel::config::TelegramConfig {
            enabled: true,
            bot_token: "test-token".to_string(),
            chat_ids: vec![BOUND_CHAT],
        }),
        ..Default::default()
    }
}

/// Write a claude-cli `.session.yaml` with a hook_token and an initial activity_status.
fn write_claude_cli_session(
    session_dir: &std::path::Path,
    hook_token: &str,
    initial_activity_status: Option<&str>,
) {
    std::fs::create_dir_all(session_dir).unwrap();
    let meta = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: SESSION_ID.to_string(),
        project_id: "test-project".to_string(),
        created_at: "2026-06-13T10:00:00Z".to_string(),
        updated_at: "2026-06-13T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: Some("/tmp/worktree-stub".to_string()),
        pid: Some(12345),
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: Some("claude-opus-4-8".to_string()),
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: initial_activity_status.map(str::to_owned),
        hook_token: Some(hook_token.to_string()),
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    write_session_metadata_on(&tddy_fs_testing::DiskFs, session_dir, &meta).unwrap();
}

/// Build a `DaemonSessionHost` wired with:
/// - `sessions_base_for_user` pointing at `sessions_base`
/// - `TelegramDaemonHooks` carrying `InMemoryTelegramSender` + a watcher sharing `tracked`
/// - a notification bus carrying Telegram's operator channel — the shape `runtime.rs` assembles
/// - A no-op user resolver (accepts OS_USER)
fn make_service(
    sessions_base: PathBuf,
    sender: Arc<InMemoryTelegramSender>,
    tracked: SharedTelegramTrackedSessionCoordinator,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_os_user| Some(sessions_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == "x" {
            Some(OS_USER.to_string())
        } else {
            None
        }
    });

    let watcher = TelegramSessionWatcher::with_elicitation_select_options_coordinator_and_tracked(
        Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        Arc::new(std::sync::Mutex::new(
            tddy_telegram_control::active_elicitation::ActiveElicitationCoordinator::new(),
        )),
        Arc::clone(&tracked),
    );
    let watcher_arc = Arc::new(tokio::sync::Mutex::new(watcher));

    let telegram = Arc::new(TelegramDaemonHooks::new(
        test_daemon_config(),
        Arc::clone(&sender)
            as Arc<dyn tddy_telegram_control::telegram_notifier::TelegramSender + Send + Sync>,
        watcher_arc,
    ));

    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        test_daemon_config(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&test_daemon_config()),
        Arc::clone(&telegram) as _,
        Arc::new(
            tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_session_notification_bus(Arc::new(
        SessionNotificationBus::new()
            .with_subscriber(Arc::new(OperatorChannelSubscriber::new(telegram))),
    ))
}

/// Shared tracked coordinator with BOUND_CHAT already tracking SESSION_ID.
fn tracked_with_bound_chat() -> SharedTelegramTrackedSessionCoordinator {
    let tracked = Arc::new(std::sync::Mutex::new(
        TelegramTrackedSessionCoordinator::new(),
    ));
    tracked
        .lock()
        .unwrap()
        .bind_chat_to_session_for_telegram_tracking(BOUND_CHAT, SESSION_ID);
    tracked
}

/// **waiting_for_input_transition_alerts_tracked_chat**: when `report_session_status` receives
/// `WaitingForInput` and a chat is tracking the session, exactly one Telegram message must be
/// sent to that chat. The message must mention input or needs.
#[tokio::test]
async fn waiting_for_input_transition_alerts_tracked_chat() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    // unified_session_dir_path appends "sessions/<id>" under the sessions_base the resolver returns.
    let session_dir = sessions_tmp.path().join("sessions").join(SESSION_ID);
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN, Some("Running"));

    let sender = Arc::new(InMemoryTelegramSender::new());
    let service = make_service(
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&sender),
        tracked_with_bound_chat(),
    );

    // When
    let response = service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: TEST_HOOK_TOKEN.to_string(),
            os_user: OS_USER.to_string(),
            status: "WaitingForInput".to_string(),
            message: String::new(),
            ..Default::default()
        }))
        .await
        .expect("report_session_status must succeed for valid claude-cli session");

    // Then
    assert!(response.into_inner().ok, "response.ok must be true");

    let recorded = sender.recorded();
    assert_eq!(
        recorded.len(),
        1,
        "exactly one Telegram message must be sent on WaitingForInput transition; got {recorded:?}"
    );
    assert_eq!(
        recorded[0].0, BOUND_CHAT,
        "message must be sent to the tracked chat; got chat_id={}",
        recorded[0].0
    );
    let text = &recorded[0].1;
    assert!(
        text.contains("input") || text.contains("needs"),
        "WaitingForInput alert must mention input or needs; got {text:?}"
    );
}

/// **done_transition_alerts_tracked_chat**: `Done` status → one message to the tracked chat,
/// text mentions finished or turn.
#[tokio::test]
async fn done_transition_alerts_tracked_chat() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_dir = sessions_tmp.path().join("sessions").join(SESSION_ID);
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN, Some("Running"));

    let sender = Arc::new(InMemoryTelegramSender::new());
    let service = make_service(
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&sender),
        tracked_with_bound_chat(),
    );

    // When
    service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: TEST_HOOK_TOKEN.to_string(),
            os_user: OS_USER.to_string(),
            status: "Done".to_string(),
            message: String::new(),
            ..Default::default()
        }))
        .await
        .expect("report_session_status must succeed");

    // Then
    let recorded = sender.recorded();
    assert_eq!(
        recorded.len(),
        1,
        "Done must send exactly one Telegram message; got {recorded:?}"
    );
    let text = &recorded[0].1;
    assert!(
        text.contains("finished") || text.contains("turn"),
        "Done alert must mention finished or turn; got {text:?}"
    );
}

/// **repeated_same_status_does_not_realert**: calling `report_session_status` twice with
/// `WaitingForInput` (no change in between) must produce exactly one Telegram message.
#[tokio::test]
async fn repeated_same_status_does_not_realert() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_dir = sessions_tmp.path().join("sessions").join(SESSION_ID);
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN, Some("Running"));

    let sender = Arc::new(InMemoryTelegramSender::new());
    let service = make_service(
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&sender),
        tracked_with_bound_chat(),
    );

    // When
    for _ in 0..2 {
        service
            .activity_service()
            .report_session_status(Request::direct(ReportSessionStatusRequest {
                session_id: SESSION_ID.to_string(),
                hook_token: TEST_HOOK_TOKEN.to_string(),
                os_user: OS_USER.to_string(),
                status: "WaitingForInput".to_string(),
                message: String::new(),
                ..Default::default()
            }))
            .await
            .expect("report_session_status must succeed");
    }

    // Then
    assert_eq!(
        sender.recorded().len(),
        1,
        "repeated same status must not send a second Telegram alert; got {:?}",
        sender.recorded()
    );
}

/// **untracked_session_falls_back_to_configured_chat_ids**: `report_session_status` with
/// `WaitingForInput` for a session no chat is tracking (e.g. started from the web UI) must fall
/// back to the daemon's configured `telegram.chat_ids` broadcast. The RPC must still return
/// `ok = true`.
#[tokio::test]
async fn untracked_session_falls_back_to_configured_chat_ids() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_dir = sessions_tmp.path().join("sessions").join(SESSION_ID);
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN, Some("Running"));

    let sender = Arc::new(InMemoryTelegramSender::new());
    // No bind — untracked session. Config still lists BOUND_CHAT in chat_ids (see test_daemon_config).
    let tracked = Arc::new(std::sync::Mutex::new(
        TelegramTrackedSessionCoordinator::new(),
    ));
    let service = make_service(
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&sender),
        tracked,
    );

    // When
    let resp = service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: TEST_HOOK_TOKEN.to_string(),
            os_user: OS_USER.to_string(),
            status: "WaitingForInput".to_string(),
            message: String::new(),
            ..Default::default()
        }))
        .await
        .expect("report_session_status must succeed even when session is untracked");

    // Then
    assert!(resp.into_inner().ok, "response.ok must be true");
    let recorded = sender.recorded();
    assert_eq!(
        recorded.len(),
        1,
        "untracked session must fall back to the configured chat_ids broadcast; got {recorded:?}"
    );
    assert_eq!(
        recorded[0].0, BOUND_CHAT,
        "fallback message must go to the configured chat_id; got chat_id={}",
        recorded[0].0
    );
}

/// **running_status_does_not_alert**: `Running` is a non-alerting status; calling
/// `report_session_status` with `Running` must not produce any Telegram message.
#[tokio::test]
async fn running_status_does_not_alert() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_dir = sessions_tmp.path().join("sessions").join(SESSION_ID);
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN, Some("Started"));

    let sender = Arc::new(InMemoryTelegramSender::new());
    let service = make_service(
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&sender),
        tracked_with_bound_chat(),
    );

    // When
    service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: TEST_HOOK_TOKEN.to_string(),
            os_user: OS_USER.to_string(),
            status: "Running".to_string(),
            message: String::new(),
            ..Default::default()
        }))
        .await
        .expect("report_session_status must succeed");

    // Then
    assert!(
        sender.recorded().is_empty(),
        "Running status must not produce a Telegram alert; got {:?}",
        sender.recorded()
    );
}
