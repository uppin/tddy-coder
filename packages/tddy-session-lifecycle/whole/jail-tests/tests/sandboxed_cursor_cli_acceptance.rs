//! Acceptance: sandboxed `cursor-cli` sessions (`StartSession.sandbox = true`).
#![allow(dead_code, unused_imports)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
#[cfg(target_os = "linux")]
use tddy_sandbox_fixtures::host_capability::host_offers;

use futures_util::StreamExt;
use tddy_core::session_metadata::read_session_metadata_on;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_sandbox_fixtures::process_is_alive;
use tddy_service::proto::session::{
    ConnectSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_terminal_rpc::TerminalSessionServiceImpl;
use tddy_terminal_rpc_interface::proto::terminal_session::{
    StreamReplayMode, StreamTerminalOutputRequest,
    TerminalSessionService as TerminalSessionServiceTrait,
};
use tddy_testing_commons::{a_stub_http_endpoint_answering_ok, stub_scripts::a_stub_agent_script};

/// A warm-up gate that answers every seeded agent ready. The suites here pin the roster and env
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

const VALID_TOKEN: &str = "valid-token";
const TEST_MODEL: &str = "composer-2.5";
const TEST_PROJECT_ID: &str = "sandbox-cursor-test-project";

/// The warm-up budget a loopback stub deserves. The production default is two minutes, sized for a
/// GPU host bringing a model up from cold; an in-repo stub either answers immediately or is not
/// running at all, so the production budget would only turn a broken fixture into a two-minute
/// hang. Supplied through the same `agent_warmup` config the operator uses — the test environment
/// picks test values, it does not get a test-only code path.
const AGENT_WARMUP_FOR_A_LOOPBACK_STUB: &str = r#"
agent_warmup:
  timeout_secs: 10
  retry_interval_ms: 50
  request_timeout_secs: 5
"#;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The config, and the `stub_binary` [`minimal_service`] installs as the host's `agent`.
fn write_config_with_cursor_binary(stub_binary: &str) -> (tempfile::TempDir, DaemonConfig, String) {
    let (dir, config) = write_daemon_config("");
    (dir, config, stub_binary.to_string())
}

/// The config the specialized-agent test runs with: the same stub binary as everywhere else, plus
/// [`AGENT_WARMUP_FOR_A_LOOPBACK_STUB`].
fn write_config_with_fast_agent_warmup(
    stub_binary: &str,
) -> (tempfile::TempDir, DaemonConfig, String) {
    let (dir, config) = write_daemon_config(AGENT_WARMUP_FOR_A_LOOPBACK_STUB);
    (dir, config, stub_binary.to_string())
}

fn write_daemon_config(extra_sections: &str) -> (tempfile::TempDir, DaemonConfig) {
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

/// Write a `fastcontext` def under `<tddyhome>/agents` whose endpoint is `base_url`. A user def
/// fully replaces the same-named builtin, so this is what points the start-time readiness gate at
/// an in-repo stub instead of the builtin's `http://localhost:30000` inference server.
fn an_agent_def_pointing_fastcontext_at(tddy_data_dir: &std::path::Path, base_url: &str) {
    let agents_dir = tddy_data_dir.join("agents");
    std::fs::create_dir_all(&agents_dir).unwrap();
    std::fs::write(
        agents_dir.join("fastcontext.yaml"),
        format!(
            "name: fastcontext\nmodel: a-stubbed-model\nbase_url: {base_url}\nreplaces:\n  - Grep\n  - Glob\n"
        ),
    )
    .unwrap();
}

/// The `ToolHost` a daemon's coding agents resolve against in these tests: a `PATH` holding the real
/// `tddy-tools`, and a `$HOME` of the test's, nothing of the machine's own.
struct ACursorToolHost {
    path: Vec<PathBuf>,
    home: PathBuf,
}

impl tddy_actions_contract::ToolHost for ACursorToolHost {
    fn env_var(&self, name: &str) -> Option<String> {
        (name == "HOME").then(|| self.home.to_string_lossy().into_owned())
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        self.path.clone()
    }

    fn is_executable_file(&self, path: &std::path::Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }
}

/// The real `tddy-tools`, built beside the test binaries.
fn tddy_tools_binary() -> PathBuf {
    tddy_workspace_bins::bin_exe("tddy-tools")
}

/// A daemon whose coding agents are bound the way the daemon runtime binds them: the agent registry
/// loaded from `<tddyhome>/tools`, resolved against a host whose `PATH` holds `tddy-tools`. Its
/// sandbox RPC bridge is installed, as the daemon installs it.
fn minimal_service(
    config: DaemonConfig,
    stub: &str,
    sessions_base: PathBuf,
) -> Arc<DaemonSessionHost> {
    // Jails are spawned on this host's backend; the first install in a test process stands.
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    // And reached through the runner's host relay.
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    let tools_dir = sessions_base.join("tools");
    std::fs::create_dir_all(&tools_dir).unwrap();
    let registry =
        tddy_coding_agent_specs::load_agent_registry(&tddy_fs_testing::DiskFs, &tools_dir)
            .expect("the agent registry loads");
    let tool_bin = sessions_base.join("tool-bin");
    std::fs::create_dir_all(&tool_bin).unwrap();
    std::os::unix::fs::symlink(tddy_tools_binary(), tool_bin.join("tddy-tools")).unwrap();
    // The stub stands for `agent` on the declared `PATH`.
    if stub.contains('/') {
        std::os::unix::fs::symlink(stub, tool_bin.join("agent")).unwrap();
    }
    let host = ACursorToolHost {
        path: vec![tool_bin],
        home: sessions_base.join("home"),
    };
    let agents = Arc::new(tddy_agent_launch::spec_launch::HostCodingAgents::new(
        registry,
        Arc::new(host),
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
    let service = DaemonSessionHost::new(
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
        agents,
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
    .with_agent_warmup(std::sync::Arc::new(AnAnsweringWarmup));
    let service = Arc::new(service);
    service.install_sandbox_rpc_bridge();
    service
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
        "projects:\n  - project_id: {}\n    name: sandbox-cursor-test\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

/// The chat id the stub `cursor-agent` mints for `create-chat`.
const STUB_CHAT_ID: &str = "f8db82db-e154-41d0-ae72-312bdf6d4d80";

/// A stub agent that echoes its argv, and mints [`STUB_CHAT_ID`] when asked for a chat.
///
/// Built through `stub_scripts::write_executable_script`, which writes through a child process: a
/// write fd held in this process could be inherited by a sibling test's forked child (a forked
/// worker never execs, so it holds it for its whole life), and Linux would then answer the exec
/// of the stub with `ETXTBSY`. See `stub_script_fork_race.rs` in `tddy-testing-commons`.
fn write_echo_argv_script(dir: &std::path::Path) -> std::path::PathBuf {
    a_stub_agent_script(dir, "stub_agent.sh")
        .with_prelude(&format!(
            "if [ \"$1\" = \"create-chat\" ]; then echo \"{STUB_CHAT_ID}\"; exit 0; fi"
        ))
        .echoing_argv()
        .then_reading_stdin()
        .build()
}

fn write_echo_argv_and_subagent_env_script(dir: &std::path::Path) -> std::path::PathBuf {
    a_stub_agent_script(dir, "stub_agent_subagent.sh")
        .with_prelude(&format!(
            "if [ \"$1\" = \"create-chat\" ]; then echo \"{STUB_CHAT_ID}\"; exit 0; fi"
        ))
        .echoing_argv()
        .then_running(r#"tr , "\n" < "$HOME/.cursor/mcp.json" | sed "s/^/MCP: /""#)
        .then_reading_stdin()
        .build()
}

fn sandbox_cursor_start_request() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        tool_path: String::new(),
        project_id: TEST_PROJECT_ID.to_string(),
        agent: String::new(),
        daemon_instance_id: String::new(),
        recipe: String::new(),
        session_type: "cursor-cli".to_string(),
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

/// **sandboxed_cursor_cli_start_persists_metadata_and_empty_livekit**: `StartSession(sandbox=true)`
/// for cursor-cli writes `sandbox: true` metadata and returns empty LiveKit fields.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn sandboxed_cursor_cli_start_persists_metadata_and_empty_livekit() {
    #[cfg(target_os = "linux")]
    if !host_offers(
        "cgroups",
        tddy_sandbox_cgroups::unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config, stub_binary) = write_config_with_cursor_binary(stub.to_str().unwrap());
    let service = minimal_service(config, &stub_binary, sessions_tmp.path().to_path_buf());

    let resp = service
        .start_session(Request::direct(sandbox_cursor_start_request()))
        .await
        .expect("sandbox cursor StartSession must succeed");
    let inner = resp.into_inner();

    assert!(inner.livekit_room.is_empty());
    assert!(inner.livekit_url.is_empty());
    assert!(inner.livekit_server_identity.is_empty());

    let session_dir = sessions_tmp.path().join("sessions").join(&inner.session_id);
    let meta = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("metadata must exist");
    assert_eq!(meta.session_type.as_deref(), Some("cursor-cli"));
    assert_eq!(meta.sandbox, Some(true));
    assert_eq!(meta.model.as_deref(), Some(TEST_MODEL));
    assert!(meta.hook_token.as_deref().is_some_and(|t| !t.is_empty()));

    if let Some(pid) = meta.pid {
        assert!(
            process_is_alive(pid),
            "sandboxed cursor-cli child pid={pid} must be alive"
        );
    }
}

/// **sandboxed_cursor_cli_connect_session_returns_empty_livekit**: `ConnectSession` for a sandboxed
/// cursor-cli session returns empty LiveKit credentials.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn sandboxed_cursor_cli_connect_session_returns_empty_livekit() {
    #[cfg(target_os = "linux")]
    if !host_offers(
        "cgroups",
        tddy_sandbox_cgroups::unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config, stub_binary) = write_config_with_cursor_binary(stub.to_str().unwrap());
    let service = minimal_service(config, &stub_binary, sessions_tmp.path().to_path_buf());

    let session_id = service
        .start_session(Request::direct(sandbox_cursor_start_request()))
        .await
        .expect("StartSession")
        .into_inner()
        .session_id;

    let connect = service
        .connect_session(Request::direct(ConnectSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id,
        }))
        .await
        .expect("ConnectSession")
        .into_inner();

    assert!(connect.livekit_room.is_empty());
    assert!(connect.livekit_url.is_empty());
    assert!(connect.livekit_server_identity.is_empty());
}

/// **sandboxed_cursor_cli_terminal_io_round_trips**: daemon bridges PTY output and the stub agent
/// argv is forwarded without implicit Cursor headless MCP flags.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn sandboxed_cursor_cli_terminal_io_round_trips() {
    #[cfg(target_os = "linux")]
    if !host_offers(
        "cgroups",
        tddy_sandbox_cgroups::unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config, stub_binary) = write_config_with_cursor_binary(stub.to_str().unwrap());
    let service = minimal_service(config, &stub_binary, sessions_tmp.path().to_path_buf());

    let session_id = service
        .start_session(Request::direct(sandbox_cursor_start_request()))
        .await
        .expect("StartSession")
        .into_inner()
        .session_id;

    let stream_resp = TerminalSessionServiceImpl::new(service.terminal_session_ports())
        .stream_terminal_output(Request::direct(StreamTerminalOutputRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.clone(),
            terminal_id: String::new(),
            initial_cols: 80,
            initial_rows: 24,
            mode: StreamReplayMode::Tail as i32,
            from_offset: 0,
            control_token: String::new(),
        }))
        .await
        .expect("stream_terminal_output");
    let mut stream = stream_resp.into_inner();

    let terminal_capture = tokio::time::timeout(Duration::from_secs(30), async {
        let mut saw_argv = false;
        let mut saw_implicit_mcp_flags = false;
        while let Some(Ok(msg)) = stream.next().await {
            let text = String::from_utf8_lossy(&msg.data);
            if text.contains("ARGV:") {
                saw_argv = true;
            }
            if text.contains("--approve-mcps")
                || text.contains("--force")
                || text.contains("--trust")
            {
                saw_implicit_mcp_flags = true;
            }
            if saw_argv {
                break;
            }
        }
        (saw_argv, saw_implicit_mcp_flags)
    })
    .await
    .unwrap_or((false, false));

    assert!(
        terminal_capture.0,
        "terminal stream must include stub agent PTY output"
    );
    assert!(
        !terminal_capture.1,
        "stub agent argv must not include implicit Cursor headless MCP flags"
    );
}

/// **sandboxed_cursor_cli_start_wires_specialized_agents_env_and_metadata**: specialized agent
/// selection persists in metadata and reaches the jailed process env.
///
/// Start gates on every specialized agent's endpoint being awake, so the agent def points at an
/// in-repo stub endpoint. Nothing outside the repo has to be running for this to pass.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn sandboxed_cursor_cli_start_wires_specialized_agents_env_and_metadata() {
    #[cfg(target_os = "linux")]
    if !host_offers(
        "cgroups",
        tddy_sandbox_cgroups::unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let inference_endpoint = a_stub_http_endpoint_answering_ok().await;
    an_agent_def_pointing_fastcontext_at(sessions_tmp.path(), &inference_endpoint.base_url());
    let stub = write_echo_argv_and_subagent_env_script(repo_dir.path());
    let (_cfg_dir, config, stub_binary) =
        write_config_with_fast_agent_warmup(stub.to_str().unwrap());
    let service = minimal_service(config, &stub_binary, sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        specialized_agents: vec!["fastcontext".to_string()],
        ..sandbox_cursor_start_request()
    };

    let resp = service
        .start_session(Request::direct(request))
        .await
        .expect("StartSession with specialized_agents");
    let inner = resp.into_inner();

    let session_dir = sessions_tmp.path().join("sessions").join(&inner.session_id);
    let meta = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).expect("metadata");
    let persisted_roster: Vec<&str> = meta.agents.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(persisted_roster, vec!["fastcontext"]);

    let stream_resp = TerminalSessionServiceImpl::new(service.terminal_session_ports())
        .stream_terminal_output(Request::direct(StreamTerminalOutputRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: inner.session_id.clone(),
            terminal_id: String::new(),
            initial_cols: 80,
            initial_rows: 24,
            mode: StreamReplayMode::Tail as i32,
            from_offset: 0,
            control_token: String::new(),
        }))
        .await
        .expect("stream_terminal_output");
    let mut stream = stream_resp.into_inner();

    let saw_subagent_env = tokio::time::timeout(Duration::from_secs(30), async {
        while let Some(Ok(msg)) = stream.next().await {
            let text = String::from_utf8_lossy(&msg.data);
            if text.contains("MCP: \"TDDY_SUBAGENT\":\"fastcontext\"") {
                return true;
            }
        }
        false
    })
    .await
    .unwrap_or(false);

    assert!(
        saw_subagent_env,
        "the tddy-tools server the jailed cursor agent is registered with must carry TDDY_SUBAGENT=fastcontext in its env block"
    );
}

/// **cursor_cli_sandbox_start_succeeds_when_sandbox_backend_available**: a `cursor-cli` start that
/// asks for a sandbox succeeds wherever the host has a jail backend, and allocates no LiveKit room.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn cursor_cli_sandbox_start_succeeds_when_sandbox_backend_available() {
    #[cfg(target_os = "linux")]
    if !host_offers(
        "cgroups",
        tddy_sandbox_cgroups::unprivileged_userns_available(),
        "unprivileged user namespaces are forbidden",
    ) {
        return;
    }

    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config, stub_binary) = write_config_with_cursor_binary(stub.to_str().unwrap());
    let service = minimal_service(config, &stub_binary, sessions_tmp.path().to_path_buf());

    let resp = service
        .start_session(Request::direct(sandbox_cursor_start_request()))
        .await
        .expect("sandbox cursor-cli must start when sandbox backend is available");

    assert!(resp.into_inner().livekit_room.is_empty());
}
