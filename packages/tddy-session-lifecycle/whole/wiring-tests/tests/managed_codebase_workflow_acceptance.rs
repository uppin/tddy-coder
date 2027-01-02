//! Acceptance tests: managed-codebase workflow for claude-cli sessions
//! (PRD: docs/ft/coder/managed-codebase-workflow.md).
//!
//! A claude-cli session started with `managed_codebase = true` and a workflow `recipe` must be
//! launched *workflow-aware*: the daemon seeds `changeset.yaml` with the recipe's start goal,
//! launches `claude` with `--append-system-prompt-file` (the recipe's orchestration prompt), and
//! injects a per-session `TDDY_SOCKET` so `tddy-tools transition` can advance the workflow. An
//! unknown recipe is rejected. These tests exercise the non-sandboxed path (a stub binary stands in
//! for `claude`), which needs no platform sandbox to run in CI.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_core::changeset::read_changeset_on;
use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::{Code, Request};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

use tddy_service::proto::session::{
    ResumeSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "valid-token";
const TEST_MODEL: &str = "claude-opus-4-8";
const TEST_PROJECT_ID: &str = "test-project";
/// The start goal of the `tdd` recipe (`TddRecipe::start_goal()`), used to assert seeding.
const TDD_START_GOAL: &str = "interview";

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

fn write_config_with_claude_cli_binary(
    stub_binary: &str,
) -> (tempfile::TempDir, AConfigAndItsAgents) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let yaml = r#"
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
    .with_host_git(tddy_git_testing::repo_git())
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_workflow_recipes(std::sync::Arc::new(
        tddy_workflow_recipes::recipe_resolve::RecipeManifests {
            worktrees: tddy_core::git_session_worktree_setup,
        },
    ))
}

/// Create a git repo with an origin remote pointing at itself so worktree setup succeeds.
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

/// Executable stub that echoes its argv (for asserting the claude argument list).
fn write_echo_argv_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude_argv.sh");
    // Hold the PTY open like a real agent: a stub that exits at once is gone from the manager before
    // the test looks it up there.
    std::fs::write(
        &script_path,
        "#!/bin/sh\necho \"ARGV: $@\"\nexec cat >/dev/null\n",
    )
    .unwrap();
    make_executable(&script_path);
    script_path
}

/// Executable stub that dumps the `TDDY_SOCKET` of the tool-server registration it was launched with
/// (for asserting per-session env injection): the agent's own environment carries no `TDDY_*`, the
/// session's `tddy-tools --mcp` server does.
fn write_env_echo_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude_env.sh");
    std::fs::write(
        &script_path,
        concat!(
            "#!/bin/sh\n",
            "cfg=\"\"; prev=\"\"\n",
            "for a in \"$@\"; do if [ \"$prev\" = \"--mcp-config\" ]; then cfg=\"$a\"; fi; prev=\"$a\"; done\n",
            "sock=$(sed -n 's/.*\"TDDY_SOCKET\": *\"\\([^\"]*\\)\".*/\\1/p' \"$cfg\" 2>/dev/null)\n",
            "echo \"ENVDUMP TDDY_SOCKET=[$sock]\"\n",
            // Hold the PTY open like a real agent (see `write_echo_argv_script`).
            "exec cat >/dev/null\n",
        ),
    )
    .unwrap();
    make_executable(&script_path);
    script_path
}

/// Executable stub that dumps both its argv and `TDDY_SOCKET` (for asserting a resumed managed
/// session is re-wired with the orchestration prompt and per-session socket).
fn write_argv_and_env_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude_argv_env.sh");
    tddy_testing_commons::remote_target::write_executable(
        &script_path,
        concat!(
            "#!/bin/sh\n",
            "echo \"ARGV: $@\"\n",
            "cfg=\"\"; prev=\"\"\n",
            "for a in \"$@\"; do if [ \"$prev\" = \"--mcp-config\" ]; then cfg=\"$a\"; fi; prev=\"$a\"; done\n",
            "sock=$(sed -n 's/.*\"TDDY_SOCKET\": *\"\\([^\"]*\\)\".*/\\1/p' \"$cfg\" 2>/dev/null)\n",
            "echo \"ENVDUMP TDDY_SOCKET=[$sock]\"\n",
            // Hold the PTY open like a real agent (see `write_echo_argv_script`).
            "exec cat >/dev/null\n",
        ),
    );
    script_path
}

fn make_executable(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A managed claude-cli StartSession request template (non-sandboxed).
fn managed_request(recipe: &str) -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: TEST_PROJECT_ID.to_string(),
        session_type: "claude-cli".to_string(),
        model: TEST_MODEL.to_string(),
        recipe: recipe.to_string(),
        managed_codebase: true,
        sandbox: false,
        ..Default::default()
    }
}

/// AC6: a managed claude-cli session seeds `changeset.yaml` `state.current` with the recipe's start
/// goal (`interview` for `tdd`) before launch.
#[tokio::test]
async fn managed_claude_cli_session_seeds_changeset_with_recipe_start_goal() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let (_cfg_dir, config) = write_config_with_claude_cli_binary("/bin/cat");
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
    );

    // When
    let session_id = service
        .start_session(Request::direct(managed_request("tdd")))
        .await
        .expect("managed claude-cli StartSession must succeed")
        .into_inner()
        .session_id;

    // Then
    let session_dir = sessions_tmp.path().join("sessions").join(&session_id);
    let changeset = read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("changeset.yaml must exist for the session");
    assert_eq!(
        changeset.state.current.as_str(),
        TDD_START_GOAL,
        "managed session must seed changeset state with the recipe start goal"
    );
}

/// AC7: a managed claude-cli session with an unknown recipe is rejected with INVALID_ARGUMENT.
#[tokio::test]
async fn managed_claude_cli_session_with_unknown_recipe_is_rejected() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let (_cfg_dir, config) = write_config_with_claude_cli_binary("/bin/cat");
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
    );

    // When
    let err = service
        .start_session(Request::direct(managed_request("no-such-recipe")))
        .await
        .expect_err("managed claude-cli StartSession with an unknown recipe must fail");

    // Then
    assert_eq!(
        err.code,
        Code::InvalidArgument,
        "unknown recipe must yield INVALID_ARGUMENT, got: {err:?}"
    );
}

/// AC8: a managed claude-cli session launches `claude` with `--append-system-prompt-file`.
#[tokio::test]
async fn managed_claude_cli_session_launches_claude_with_orchestration_prompt_file() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub_dir = tempfile::tempdir().unwrap();
    let stub = write_echo_argv_script(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_claude_cli_binary(stub.to_str().unwrap());
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&manager),
    );

    // When
    let session_id = service
        .start_session(Request::direct(managed_request("tdd")))
        .await
        .expect("managed claude-cli StartSession must succeed")
        .into_inner()
        .session_id;

    // Then
    let handle = manager
        .get(&session_id)
        .await
        .expect("session must be registered in the manager");
    let output = a_capture_showing(&handle.capture, "ARGV:", PTY_STUB_OUTPUT).await;
    assert!(
        output.contains("--append-system-prompt-file"),
        "managed session must launch claude with --append-system-prompt-file; got: {output:?}"
    );
}

/// AC9: a managed claude-cli session launches `claude` with a per-session `TDDY_SOCKET` in its env.
#[tokio::test]
async fn managed_claude_cli_session_launches_claude_with_tddy_socket_in_env() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub_dir = tempfile::tempdir().unwrap();
    let stub = write_env_echo_script(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_claude_cli_binary(stub.to_str().unwrap());
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&manager),
    );

    // When
    let session_id = service
        .start_session(Request::direct(managed_request("tdd")))
        .await
        .expect("managed claude-cli StartSession must succeed")
        .into_inner()
        .session_id;

    // Then
    let handle = manager
        .get(&session_id)
        .await
        .expect("session must be registered in the manager");
    let output = a_capture_showing(&handle.capture, "ENVDUMP TDDY_SOCKET=[", PTY_STUB_OUTPUT).await;
    assert!(
        !output.contains("ENVDUMP TDDY_SOCKET=[]"),
        "managed session must inject a non-empty per-session TDDY_SOCKET; got: {output:?}"
    );
}

/// AC12: resuming a managed claude-cli session re-wires the orchestration prompt and per-session
/// TDDY_SOCKET (a resumed managed session stays workflow-aware, not relaunched as a plain session).
#[tokio::test]
async fn resuming_a_managed_claude_cli_session_re_wires_orchestration_and_socket() {
    // Given — an inactive managed claude-cli session (metadata records the recipe) in a worktree
    let worktree = tempfile::tempdir().unwrap();
    let sessions_tmp = tempfile::tempdir().unwrap();
    let session_id = "01900000-0000-7000-8000-0000000000aa";
    let session_dir = sessions_tmp.path().join("sessions").join(session_id);
    std::fs::create_dir_all(&session_dir).unwrap();

    let meta = SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: session_id.to_string(),
        project_id: TEST_PROJECT_ID.to_string(),
        created_at: "2026-07-03T10:00:00Z".to_string(),
        updated_at: "2026-07-03T10:05:00Z".to_string(),
        status: "inactive".to_string(),
        repo_path: Some(worktree.path().to_string_lossy().to_string()),
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: Some(TEST_MODEL.to_string()),
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: None,
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: Some("tdd".to_string()),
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
    let stub = write_argv_and_env_script(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_claude_cli_binary(stub.to_str().unwrap());
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&manager),
    );

    // When
    service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.to_string(),
            legacy_connect: false,
        }))
        .await
        .expect("resuming a managed claude-cli session must succeed");

    // Then — the relaunched process is workflow-aware again
    let handle = manager
        .get(session_id)
        .await
        .expect("resumed session must be registered in the manager");
    let output = a_capture_showing(&handle.capture, "ENVDUMP", PTY_STUB_OUTPUT).await;
    assert!(
        output.contains("--append-system-prompt-file"),
        "resumed managed session must re-inject the orchestration prompt; got: {output:?}"
    );
    assert!(
        !output.contains("ENVDUMP TDDY_SOCKET=[]"),
        "resumed managed session must re-inject a non-empty per-session TDDY_SOCKET; got: {output:?}"
    );
}
