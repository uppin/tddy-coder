//! Acceptance: a launched or resumed claude-cli session's main terminal is recorded to its session
//! directory (`terminals/main.capture`), so its history outlives the process
//! (feature: docs/ft/daemon/terminal-sessions.md § History of a stopped agent terminal).
//!
//! The agent is a stub that prints and then stays alive, so the periodic write (50 ms here) is what
//! the tests observe: registration happens at launch and at resume, not by hand.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    ResumeSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::session_dir_recorded_history::main_capture_recording_path;
use tddy_task_terminal::CaptureRecording;
use tddy_testing_commons::wait::eventually;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "valid-token";
const TEST_MODEL: &str = "claude-opus-4-8";
const TEST_PROJECT_ID: &str = "test-project";

/// The OS user the test process runs as — a real, resolvable user (same-user, so the interactive
/// claude-cli spawn needs no privilege drop). Fixtures use this rather than a fabricated name so
/// impersonation resolves during the spawn.
fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// A daemon config, and the coding agents the host installs: `claude` is the stub.
type AConfigAndItsAgents = (
    DaemonConfig,
    Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
);

fn write_config_with_binary(stub_binary: &str) -> (tempfile::TempDir, AConfigAndItsAgents) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let yaml = r#"
allowed_tools:
  - path: /bin/true
    label: true
"#;
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", std::path::Path::new(stub_binary))],
    );
    (dir, (config, agents))
}

fn minimal_service_with_manager(
    (config, agents): AConfigAndItsAgents,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver = Arc::new(move |token| {
        if token == VALID_TOKEN {
            Some(resolved_user.clone())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        manager,
        agents,
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_host_git(tddy_git_testing::repo_git())
}

fn create_test_repo_with_origin(dir: &std::path::Path) {
    let run = |args: &[&str], envs: &[(&str, &str)]| {
        let mut cmd = tddy_workspace_bins::git_stub::command();
        cmd.args(args).current_dir(dir);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.output().expect("git command failed");
    };
    let author_env = &[
        ("GIT_AUTHOR_NAME", "Test"),
        ("GIT_AUTHOR_EMAIL", "t@t.com"),
        ("GIT_COMMITTER_NAME", "Test"),
        ("GIT_COMMITTER_EMAIL", "t@t.com"),
    ];
    run(&["init", "-b", "main"], &[]);
    run(&["config", "user.email", "t@t.com"], &[]);
    run(&["config", "user.name", "Test"], &[]);
    run(&["commit", "--allow-empty", "-m", "init"], author_env);
    run(&["remote", "add", "origin", dir.to_str().unwrap()], &[]);
    run(&["push", "-u", "origin", "main"], &[]);
}

fn register_project(projects_dir: &std::path::Path, repo_path: &std::path::Path) {
    std::fs::create_dir_all(projects_dir).unwrap();
    let yaml = format!(
        "projects:\n  - project_id: {}\n    name: test-project\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

fn write_staying_alive_stub(dir: &std::path::Path) -> PathBuf {
    let script_path = dir.join("stub_claude.sh");
    std::fs::write(
        &script_path,
        "#!/bin/sh\necho STUB-AGENT-OUTPUT\nsleep 60\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    script_path
}

fn a_manager_recording_every_50_ms() -> Arc<CliSessionManager> {
    Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_recording_interval(Duration::from_millis(50)),
    )
}

/// A safety net for the stub to print and the periodic write to land, not a prediction.
const OBSERVE: Duration = Duration::from_secs(10);

/// The recording at `path` once it holds the stub's output.
async fn recording_of_the_stub(path: &std::path::Path) -> CaptureRecording {
    eventually("a recording of the stub agent's output", OBSERVE, || {
        let recording = CaptureRecording::read_on(&tddy_fs_testing::DiskFs, path)
            .map_err(|e| format!("{} is not a readable recording yet: {e}", path.display()))?;
        if String::from_utf8_lossy(&recording.data).contains("STUB-AGENT-OUTPUT") {
            Ok(recording)
        } else {
            Err(format!(
                "the recording holds {:?}, not yet the stub's output",
                String::from_utf8_lossy(&recording.data)
            ))
        }
    })
    .await
}

#[tokio::test]
#[serial_test::serial]
async fn a_started_session_records_its_main_terminal() {
    // Given a project and a stub agent that prints and stays alive
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub_dir = tempfile::tempdir().unwrap();
    let stub = write_staying_alive_stub(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_binary(stub.to_str().unwrap());
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        a_manager_recording_every_50_ms(),
    );

    // When a claude-cli session is started
    let started = service
        .start_session(Request::direct(StartSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            project_id: TEST_PROJECT_ID.to_string(),
            session_type: "claude-cli".to_string(),
            model: TEST_MODEL.to_string(),
            ..Default::default()
        }))
        .await
        .expect("StartSession must succeed")
        .into_inner();

    // Then its main terminal is recorded in its session directory without anyone registering it
    let path = main_capture_recording_path(sessions_tmp.path(), &started.session_id);
    recording_of_the_stub(&path).await;
}

#[tokio::test]
#[serial_test::serial]
async fn a_resumed_session_records_its_main_terminal() {
    // Given an inactive claude-cli session on disk and a stub agent that prints and stays alive
    let worktree_dir = tempfile::tempdir().unwrap();
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_id = "01900000-0000-7000-8000-000000000005";
    let sessions_base = sessions_tmp.path().join(current_os_user());
    let session_dir = sessions_base.join("sessions").join(session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    let meta = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: session_id.to_string(),
        project_id: TEST_PROJECT_ID.to_string(),
        created_at: "2026-06-06T10:00:00Z".to_string(),
        updated_at: "2026-06-06T10:05:00Z".to_string(),
        status: "inactive".to_string(),
        repo_path: Some(worktree_dir.path().to_str().unwrap().to_string()),
        session_type: Some("claude-cli".to_string()),
        model: Some(TEST_MODEL.to_string()),
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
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
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &meta).unwrap();
    let stub_dir = tempfile::tempdir().unwrap();
    let stub = write_staying_alive_stub(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_binary(stub.to_str().unwrap());
    let service = minimal_service_with_manager(
        config,
        sessions_base.clone(),
        a_manager_recording_every_50_ms(),
    );

    // When it is resumed
    service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.to_string(),
            legacy_connect: false,
        }))
        .await
        .expect("ResumeSession must succeed");

    // Then its main terminal is recorded in its session directory
    let path = main_capture_recording_path(&sessions_base, session_id);
    recording_of_the_stub(&path).await;
}
