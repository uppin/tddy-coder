//! Acceptance: StartSession with `ssh_config_host` materializes the worktree on the SSH target
//! and persists the alias on `.session.yaml`.
//!
//! Empty alias is today's local worktree. A set alias never falls back to LocalShell.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_core::read_session_metadata_on;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service::proto::session::{SessionService as SessionServiceTrait, StartSessionRequest};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::remote_target::StandInSshTarget;

const VALID_TOKEN: &str = "valid-token";
const TEST_MODEL: &str = "claude-opus-4-8";
const TEST_PROJECT_ID: &str = "test-project";
const SSH_ALIAS: &str = "buildbox";

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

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
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_key_settler(std::sync::Arc::new(tddy_ssh_key::SshKeyLoader))
}

fn create_test_repo_with_origin(dir: &std::path::Path) {
    let run = |args: &[&str]| {
        tddy_workspace_bins::git_stub::command()
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git command failed");
    };
    let author_env = |cmd: &mut std::process::Command| {
        cmd.env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "t@t.com");
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "t@t.com"]);
    run(&["config", "user.name", "Test"]);
    let mut commit = tddy_workspace_bins::git_stub::command();
    commit
        .args(["commit", "--allow-empty", "-m", "init"])
        .current_dir(dir);
    author_env(&mut commit);
    commit.output().expect("commit");
    run(&["remote", "add", "origin", dir.to_str().unwrap()]);
    let mut push = tddy_workspace_bins::git_stub::command();
    push.args(["push", "-u", "origin", "main"]).current_dir(dir);
    author_env(&mut push);
    push.output().expect("push");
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

fn ssh_exec_start_request() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: TEST_PROJECT_ID.to_string(),
        session_type: "claude-cli".to_string(),
        model: TEST_MODEL.to_string(),
        managed_codebase: true,
        sandbox: false,
        ssh_config_host: SSH_ALIAS.to_string(),
        ..Default::default()
    }
}

/// StartSession with an SSH Host alias records that alias and a remote worktree path — not a
/// local `.worktrees/` checkout on this daemon.
#[tokio::test]
async fn start_with_ssh_config_host_materializes_a_remote_worktree_path_on_metadata() {
    // Given — the machine behind the alias: a stand-in `ssh` first on this process's `PATH`
    let _target = StandInSshTarget::behind_ssh();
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
        .start_session(Request::direct(ssh_exec_start_request()))
        .await
        .expect("StartSession with ssh_config_host must succeed")
        .into_inner()
        .session_id;

    // Then
    let session_dir = sessions_tmp.path().join("sessions").join(&session_id);
    let metadata = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect(".session.yaml must exist");
    assert_eq!(
        metadata.ssh_config_host.as_deref(),
        Some(SSH_ALIAS),
        "the alias must be persisted so exec and resume keep using RemoteShell"
    );
    let repo_path = metadata
        .repo_path
        .as_deref()
        .expect("a remote worktree path must be recorded");
    assert!(
        !repo_path.starts_with(repo_dir.path().to_string_lossy().as_ref()),
        "the worktree must not be the local project checkout; got {repo_path}"
    );
    assert!(
        repo_path.contains(".worktrees") || repo_path.starts_with('/'),
        "the recorded path is the worktree on the SSH target; got {repo_path}"
    );
}
