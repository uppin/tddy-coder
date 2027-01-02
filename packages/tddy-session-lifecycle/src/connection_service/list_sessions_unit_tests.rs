// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use super::*;
use std::fs;
use tddy_core::output::SESSIONS_SUBDIR;
use tddy_core::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_service_interface::proto::session::ListSessionsRequest;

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
    let sessions_base_resolver: SessionsBaseResolver = Arc::new(move |_| Some(base.clone()));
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
        sessions_base.clone(),
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        crate::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        crate::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(Arc::new(crate::test_util::NoContextDocuments))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_host_git(tddy_git_testing::repo_git())
}

#[tokio::test]
async fn list_sessions_unit_returns_new_metadata_fields() {
    let temp = tempfile::tempdir().unwrap();
    let session_id = "list-test-session-001";
    let session_dir = temp.path().join(SESSIONS_SUBDIR).join(session_id);
    fs::create_dir_all(&session_dir).unwrap();

    let metadata = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: session_id.to_string(),
        project_id: "".to_string(),
        created_at: "2026-06-21T10:00:00Z".to_string(),
        updated_at: "2026-06-21T12:00:00Z".to_string(),
        status: "exited".to_string(),
        repo_path: Some("/home/dev/repo".to_string()),
        pid: None,
        tool: Some("tddy-coder".to_string()),
        livekit_room: Some("room-xyz-ct".to_string()),
        pending_elicitation: false,
        previous_session_id: Some("ancestor-session".to_string()),
        session_type: Some("tool".to_string()),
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
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata).unwrap();

    let service = make_unit_service(temp.path().to_path_buf());
    let result = service
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: "valid".to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await;
    assert!(result.is_ok());
    let sessions = result.unwrap().into_inner().sessions;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].tool, "tddy-coder");
    assert_eq!(sessions[0].session_type, "tool");
    assert_eq!(sessions[0].updated_at, "2026-06-21T12:00:00Z");
    assert_eq!(sessions[0].previous_session_id, "ancestor-session");
    assert_eq!(sessions[0].livekit_room, "room-xyz-ct");
    assert_eq!(sessions[0].display_name, "");
}

#[tokio::test]
async fn list_sessions_lists_the_name_a_session_was_given() {
    // Given a named session
    let temp = tempfile::tempdir().unwrap();
    let session_id = "list-test-session-named";
    let session_dir = temp.path().join(SESSIONS_SUBDIR).join(session_id);
    fs::create_dir_all(&session_dir).unwrap();
    let metadata: SessionMetadata = serde_yaml::from_str(&format!(
        "session_id: {session_id}\nproject_id: p\ncreated_at: \"2026-11-15T10:00:00Z\"\n\
         updated_at: \"2026-11-15T10:00:00Z\"\nstatus: exited\nsession_type: workspace\n\
         display_name: Fix the login flow\n"
    ))
    .unwrap();
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata).unwrap();

    // When
    let sessions = make_unit_service(temp.path().to_path_buf())
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: "valid".to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await
        .unwrap()
        .into_inner()
        .sessions;

    // Then
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].display_name, "Fix the login flow");
}
