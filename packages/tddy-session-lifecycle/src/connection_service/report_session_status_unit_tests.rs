// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use super::*;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::SessionMetadata;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_service_interface::proto::activity::{ActivityService as _, ReportSessionStatusRequest};

const TEST_HOOK_TOKEN: &str = "tok-unit-hook-abc123";
const TEST_OS_USER: &str = "u";

fn make_unit_config() -> crate::config::DaemonConfig {
    let yaml = "";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"u\"\n  os_user: \"u\"\n",
    )
    .unwrap();
    crate::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn make_unit_service(sessions_base: std::path::PathBuf) -> DaemonSessionHost {
    let config = make_unit_config();
    let base = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver = Arc::new(move |os_user| {
        if os_user == TEST_OS_USER {
            Some(base.clone())
        } else {
            None
        }
    });
    let user_resolver: SessionUserResolver = Arc::new(|token| {
        if token == "valid" {
            Some("u".to_string())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base_resolver,
        sessions_base,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        crate::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        crate::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
}

fn write_claude_cli_session(session_dir: &std::path::Path, hook_token: &str) {
    let session_id = session_dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let metadata = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id,
        project_id: "proj-hook-unit".to_string(),
        created_at: "2026-06-13T10:00:00Z".to_string(),
        updated_at: "2026-06-13T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: Some("/tmp/worktrees/hook-test".to_string()),
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: Some("claude-sonnet-4-6".to_string()),
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: None,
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
    tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, session_dir, &metadata).unwrap();
}

/// Happy path: valid hook_token, claude-cli session, known status → activity_status written
/// to `.session.yaml`.
#[tokio::test]
async fn report_session_status_writes_activity_status_to_session_yaml() {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_id = "hook-writes-status-1";
    let session_dir = unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN);

    let service = make_unit_service(sessions_base);
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "Running".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let response = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap();
    assert!(response.into_inner().ok, "ok must be true on success");

    let meta = tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
    assert_eq!(
        meta.activity_status.as_deref(),
        Some("Running"),
        "activity_status must be written to .session.yaml"
    );
}

/// Missing session → NotFound.
#[tokio::test]
async fn report_session_status_rejects_unknown_session() {
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_service(temp.path().to_path_buf());
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: "no-such-session".to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "Running".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let err = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap_err();
    assert_eq!(err.code, tddy_rpc::Code::NotFound);
}

/// Wrong hook_token → PermissionDenied.
#[tokio::test]
async fn report_session_status_rejects_bad_hook_token() {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_id = "hook-bad-token-1";
    let session_dir = unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN);

    let service = make_unit_service(sessions_base);
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: "wrong-token".to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "Running".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let err = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap_err();
    assert_eq!(err.code, tddy_rpc::Code::PermissionDenied);
}

/// Non-claude-cli session (tool session) → FailedPrecondition.
#[tokio::test]
async fn report_session_status_rejects_non_claude_cli_session() {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_id = "hook-non-cli-session-1";
    let session_dir = unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();

    // Tool session — no session_type = "claude-cli", no hook_token.
    let metadata = SessionMetadata {
        display_name: None,
        effort: None,
        session_id: session_id.to_string(),
        project_id: "proj-hook-unit".to_string(),
        created_at: "2026-06-13T10:00:00Z".to_string(),
        updated_at: "2026-06-13T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: None,
        pid: Some(99999),
        tool: Some("tddy-coder".to_string()),
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: None,
        model: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: None,
        hook_token: None,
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
        owner_subject: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
        .unwrap();

    let service = make_unit_service(sessions_base);
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "Running".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let err = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap_err();
    assert_eq!(err.code, tddy_rpc::Code::FailedPrecondition);
}

/// Unknown status string (not in the known set) → InvalidArgument.
#[tokio::test]
async fn report_session_status_rejects_unknown_status_string() {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_id = "hook-bad-status-1";
    let session_dir = unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN);

    let service = make_unit_service(sessions_base);
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "UnknownBadStatus".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let err = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap_err();
    assert_eq!(err.code, tddy_rpc::Code::InvalidArgument);
}

/// Path-traversal in session_id (`../../etc`) → InvalidArgument before any IO.
#[tokio::test]
async fn report_session_status_rejects_session_id_path_traversal() {
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_service(temp.path().to_path_buf());
    let request = Request::direct(ReportSessionStatusRequest {
        session_id: "../../etc/passwd".to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: "Running".to_string(),
        message: String::new(),
        ..Default::default()
    });
    let err = service
        .activity_service()
        .report_session_status(request)
        .await
        .unwrap_err();
    assert_eq!(err.code, tddy_rpc::Code::InvalidArgument);
}

fn reporting(session_id: &str, status: &str, message: &str) -> Request<ReportSessionStatusRequest> {
    Request::direct(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: TEST_HOOK_TOKEN.to_string(),
        os_user: TEST_OS_USER.to_string(),
        status: status.to_string(),
        message: message.to_string(),
        ..Default::default()
    })
}

/// A claude-cli session reported waiting with no tool and no structured question pending — the
/// `idle_prompt` `Notification` — waits for input with nothing to answer: no pending question is
/// recorded, since one is never written without a request id (`#coder-start` 6/10).
#[tokio::test]
async fn waiting_for_input_with_nothing_asked_records_no_pending_question() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let session_id = "hook-pending-question-1";
    let session_dir = unified_session_dir_path(temp.path(), session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN);
    let service = make_unit_service(temp.path().to_path_buf());

    // When
    service
        .activity_service()
        .report_session_status(reporting(
            session_id,
            "WaitingForInput",
            "Claude is waiting for your input",
        ))
        .await
        .unwrap();

    // Then
    let meta = tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
    assert_eq!(meta.activity_status.as_deref(), Some("WaitingForInput"));
    assert_eq!(
        tddy_core::pending_question::read_pending_question_on(
            &tddy_fs_testing::DiskFs,
            &session_dir
        )
        .unwrap(),
        None
    );
}

/// Any status after `WaitingForInput` means the session stopped waiting.
#[tokio::test]
async fn the_next_status_clears_the_pending_question() {
    // Given a session waiting on a question
    let temp = tempfile::tempdir().unwrap();
    let session_id = "hook-pending-question-2";
    let session_dir = unified_session_dir_path(temp.path(), session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_claude_cli_session(&session_dir, TEST_HOOK_TOKEN);
    let service = make_unit_service(temp.path().to_path_buf());
    service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            hook_event_name: "PermissionRequest".to_string(),
            tool_name: "Bash".to_string(),
            tool_input_json: r#"{"command":"cargo publish"}"#.to_string(),
            ..reporting(session_id, "WaitingForInput", "").into_inner()
        }))
        .await
        .unwrap();
    assert!(
        tddy_core::pending_question::read_pending_question_on(
            &tddy_fs_testing::DiskFs,
            &session_dir
        )
        .unwrap()
        .is_some(),
        "the permission request is recorded as the pending question"
    );

    // When it is reported running again
    service
        .activity_service()
        .report_session_status(reporting(session_id, "Running", ""))
        .await
        .unwrap();

    // Then
    assert_eq!(
        tddy_core::pending_question::read_pending_question_on(
            &tddy_fs_testing::DiskFs,
            &session_dir
        )
        .unwrap(),
        None
    );
}
