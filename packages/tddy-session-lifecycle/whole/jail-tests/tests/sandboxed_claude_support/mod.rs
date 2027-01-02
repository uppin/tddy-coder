//! The daemon the sandboxed `claude-cli` suites start a session on: a real git repo with
//! `origin/main` registered as a project, the daemon's coding agents resolved against a stub
//! `claude` and the built `tddy-tools`, and its sandbox RPC bridge installed.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_service::proto::session::StartSessionRequest;
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

pub(crate) const VALID_TOKEN: &str = "valid-token";
pub(crate) const TEST_MODEL: &str = "claude-opus-4-8";
pub(crate) const TEST_PROJECT_ID: &str = "sandbox-test-project";

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub(crate) fn write_config() -> (tempfile::TempDir, DaemonConfig) {
    write_daemon_config("")
}

pub(crate) fn write_daemon_config(extra_sections: &str) -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().unwrap();
    let yaml = format!(
        r#"
allowed_tools:
  - path: /bin/true
    label: true
{extra_sections}"#
    );
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"testuser\"\n  os_user: \"testuser\"\n",
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    (dir, config)
}

pub(crate) fn minimal_service(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
    // Jails are spawned on this host's backend; the first install in a test process stands.
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    // And reached through the runner's host relay.
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == VALID_TOKEN {
            Some("testuser".to_string())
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
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        tddy_agent_launch::host_coding_agents::no_coding_agents(std::sync::Arc::new(
            tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
        )),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_tools(tddy_tool_engine::session_tools())
    .with_conversation_worktrees(std::sync::Arc::new(
        tddy_subagent_worktree::GitConversationWorktrees,
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_agent_warmup(std::sync::Arc::new(AnAnsweringWarmup))
}

/// A warm-up gate that answers every seeded agent ready. These suites pin the roster and env
/// wiring of a sandboxed start, not the gate: the gate's own behavior — probes, budgets, the
/// failure a never-ready agent reports — is `tddy-discovery`'s suite
/// (`specialized_agent_warmup_acceptance`). A host that seeded agents must still be wired a
/// gate, because the unwired port refuses a seeded start rather than waving it through.
struct AnAnsweringWarmup;

#[async_trait::async_trait]
impl tddy_discovery_api::api::warmup::AgentWarmup for AnAnsweringWarmup {
    async fn warm_up_agents(
        &self,
        _defs: &[tddy_discovery_api::api::agent_def::SpecializedAgentDef],
        _opts: &tddy_discovery_api::api::warmup::WarmupOptions,
    ) -> Result<(), tddy_discovery_api::api::warmup::AgentWarmupError> {
        Ok(())
    }
}

/// `<sessions_base>/stub-bin` holding a link to the built `tddy-tools`: what the `claude` tool
/// definition resolves against on a host whose coding agents are installed. `claude` itself is the
/// the stub passed to [`a_service_with_coding_agents`].
pub(crate) fn a_stub_bin_with_tddy_tools(sessions_base: &std::path::Path) -> PathBuf {
    let stub_bin = sessions_base.join("stub-bin");
    std::fs::create_dir_all(&stub_bin).unwrap();
    let stub_bin = std::fs::canonicalize(stub_bin).unwrap();
    let tddy_tools = tddy_workspace_bins::bin_exe("tddy-tools");
    std::os::unix::fs::symlink(tddy_tools, stub_bin.join("tddy-tools")).unwrap();
    stub_bin
}

/// [`minimal_service`] with the daemon's coding agents installed, as the runtime installs them: a
/// sandboxed `claude-cli` session is launched from the `claude` tool definition, resolved on a
/// `PATH` of `stub_bin` alone. A sandboxed launch reaches the jail over the sandbox RPC bridge,
/// which the daemon runtime installs at mount.
pub(crate) fn a_service_with_coding_agents(
    config: DaemonConfig,
    sessions_base: PathBuf,
    stub_bin: PathBuf,
    stub: &std::path::Path,
) -> Arc<DaemonSessionHost> {
    // The stub stands for `claude` on the declared `PATH`.
    let _ = std::os::unix::fs::symlink(stub, stub_bin.join("claude"));
    let registry = tddy_coding_agent_specs::load_agent_registry(
        &tddy_fs_testing::DiskFs,
        &sessions_base.join("tools"),
    )
    .expect("the agent registry loads");
    let host = Arc::new(
        minimal_service(config, sessions_base).with_coding_agents(Arc::new(
            tddy_agent_launch::spec_launch::HostCodingAgents::new(
                registry,
                Arc::new(APathHost(vec![stub_bin])),
            ),
        )),
    );
    host.install_sandbox_rpc_bridge();
    host
}

/// A tool host with a declared `PATH` over the real filesystem: nothing of the real machine's
/// `PATH` or `TDDY_*_BINARY` variables reaches resolution.
pub(crate) struct APathHost(Vec<PathBuf>);

impl tddy_actions_contract::ToolHost for APathHost {
    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        self.0.clone()
    }

    fn is_executable_file(&self, path: &std::path::Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }
}

pub(crate) fn create_test_repo_with_origin(dir: &std::path::Path) {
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

pub(crate) fn register_project(projects_dir: &std::path::Path, repo_path: &std::path::Path) {
    std::fs::create_dir_all(projects_dir).unwrap();
    let yaml = format!(
        "projects:\n  - project_id: {}\n    name: sandbox-test\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

pub(crate) fn write_echo_argv_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude.sh");
    std::fs::write(&script_path, "#!/bin/sh\necho \"ARGV: $@\"\ncat\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script_path
}

pub(crate) fn sandbox_start_request() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        tool_path: String::new(),
        project_id: TEST_PROJECT_ID.to_string(),
        agent: String::new(),
        daemon_instance_id: String::new(),
        recipe: String::new(),
        session_type: "claude-cli".to_string(),
        model: TEST_MODEL.to_string(),
        branch_worktree_intent: String::new(),
        new_branch_name: String::new(),
        selected_integration_base_ref: String::new(),
        selected_branch_to_work_on: String::new(),
        initial_prompt: String::new(),
        permission_mode: String::new(),
        work_queue_parent: String::new(),
        sandbox: true,
        managed_codebase: false,
        specialized_agents: vec![],
        ..Default::default()
    }
}
