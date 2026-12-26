//! Acceptance: sandboxed `claude-cli` sessions (`StartSession.sandbox = true`).
//!
//! macOS-only integration tests use Seatbelt + `tddy-tools sandbox-runner`.
//! Non-darwin platforms get `failed_precondition` without fallback.
//!
//! Several imports and helpers here are consumed only by the `#[cfg(target_os = "macos")]`
//! Seatbelt tests, so they read as unused when building for other targets. Relax those lints
//! file-wide rather than scatter per-item `cfg_attr`s across a platform-multiplexed test file.
#![allow(dead_code, unused_imports)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tddy_core::session_metadata::read_session_metadata_on;
use tddy_daemon_kernel::config::DaemonConfig;
#[cfg(not(target_os = "macos"))]
use tddy_rpc::Code;
use tddy_rpc::Request;
use tddy_sandbox_fixtures::process_is_alive;
use tddy_service::proto::session::{
    ConnectSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_terminal_rpc::proto::terminal_session::{
    StreamReplayMode, StreamTerminalOutputRequest,
    TerminalSessionService as TerminalSessionServiceTrait,
};
use tddy_testing_commons::a_stub_http_endpoint_answering_ok;

const VALID_TOKEN: &str = "valid-token";
const TEST_MODEL: &str = "claude-opus-4-8";
const TEST_PROJECT_ID: &str = "sandbox-test-project";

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

fn write_config() -> (tempfile::TempDir, DaemonConfig) {
    write_daemon_config("")
}

/// The config the specialized-agent tests run with: the same stub binary as everywhere else, plus
/// [`AGENT_WARMUP_FOR_A_LOOPBACK_STUB`].
fn write_config_with_fast_agent_warmup() -> (tempfile::TempDir, DaemonConfig) {
    write_daemon_config(AGENT_WARMUP_FOR_A_LOOPBACK_STUB)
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
    let config = DaemonConfig::load_on(&tddy_fs::DiskFs, &config_path).expect("config must parse");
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

fn minimal_service(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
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
        config.clone(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        tddy_agent_launch::host_coding_agents::no_coding_agents(&tddy_fs_testing::disk_fs()),
    )
}

/// `<sessions_base>/stub-bin` holding a stub `claude` and a link to the built `tddy-tools`: what
/// the `claude` tool definition resolves against on a host whose coding agents are installed.
#[cfg(not(target_os = "macos"))]
fn a_stub_bin_with_claude_and_tddy_tools(sessions_base: &std::path::Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_base);
    let claude = stub_bin.join("claude");
    std::fs::write(&claude, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    stub_bin
}

/// `<sessions_base>/stub-bin` holding a link to the built `tddy-tools`: the `PATH` a sandboxed
/// `claude-cli` start resolves the jail's `tddy-tools` on, while `claude` itself is the configured
/// the stub passed to [`a_service_with_coding_agents`].
fn a_stub_bin_with_tddy_tools(sessions_base: &std::path::Path) -> PathBuf {
    let stub_bin = sessions_base.join("stub-bin");
    std::fs::create_dir_all(&stub_bin).unwrap();
    let stub_bin = std::fs::canonicalize(stub_bin).unwrap();
    let tddy_tools = std::env::var_os("CARGO_BIN_EXE_tddy-tools")
        .map(PathBuf::from)
        .unwrap_or_else(|| tddy_workspace_bins::workspace_bin("tddy-tools"));
    std::os::unix::fs::symlink(tddy_tools, stub_bin.join("tddy-tools")).unwrap();
    stub_bin
}

/// [`minimal_service`] with the daemon's coding agents installed, as the runtime installs them: a
/// sandboxed `claude-cli` session is launched from the `claude` tool definition, resolved on a
/// `PATH` of `stub_bin` alone. A sandboxed launch reaches the jail over the sandbox RPC bridge,
/// which the daemon runtime installs at mount.
fn a_service_with_coding_agents(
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
struct APathHost(Vec<PathBuf>);

impl tddy_actions::tool::ToolHost for APathHost {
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
        "projects:\n  - project_id: {}\n    name: sandbox-test\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

fn write_echo_argv_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude.sh");
    std::fs::write(&script_path, "#!/bin/sh\necho \"ARGV: $@\"\ncat\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script_path
}

/// Like [`write_echo_argv_script`], but also echoes `TDDY_SUBAGENT` so a test can confirm the
/// specialized-agent env overlay actually reached the spawned process inside the jail.
fn write_echo_argv_and_subagent_env_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude_subagent.sh");
    std::fs::write(
        &script_path,
        "#!/bin/sh\necho \"ARGV: $@\"\necho \"TDDY_SUBAGENT=$TDDY_SUBAGENT\"\ncat\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script_path
}

fn sandbox_start_request() -> StartSessionRequest {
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

/// **start_session_sandbox_unsupported_on_non_darwin**: requesting a sandboxed claude-cli session
/// on non-macOS hosts returns `failed_precondition` — no silent fallback to unsandboxed spawn.
#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn start_session_sandbox_unsupported_on_non_darwin() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub_bin = a_stub_bin_with_claude_and_tddy_tools(sessions_tmp.path());
    let (_cfg_dir, config) = write_config();
    let stub = stub_bin.join("claude");
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    // When
    let err = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect_err("sandbox StartSession must fail on non-darwin");

    // Then
    assert_eq!(
        err.code,
        Code::FailedPrecondition,
        "unsupported sandbox must map to failed_precondition"
    );
    assert!(
        err.message.contains("sandbox unsupported"),
        "error must explain sandbox is unavailable: {}",
        err.message
    );
}

/// **sandboxed_claude_cli_start_persists_metadata_and_empty_livekit**: `StartSession(sandbox=true)`
/// writes `sandbox: true` metadata and returns empty LiveKit fields.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn sandboxed_claude_cli_start_persists_metadata_and_empty_livekit() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config) = write_config();
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    // When
    let resp = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect("sandbox StartSession must succeed on darwin");
    let inner = resp.into_inner();

    // Then — response
    assert!(
        inner.livekit_room.is_empty() && inner.livekit_url.is_empty(),
        "sandboxed claude-cli must not allocate LiveKit"
    );

    let session_dir = sessions_tmp.path().join("sessions").join(&inner.session_id);
    let meta =
        read_session_metadata_on(&tddy_fs::DiskFs, &session_dir).expect(".session.yaml must exist");
    assert_eq!(meta.sandbox, Some(true));
    assert_eq!(meta.session_type.as_deref(), Some("claude-cli"));
    assert!(meta.pid.is_some());
    assert!(process_is_alive(meta.pid.unwrap()));
}

/// **sandboxed_claude_cli_starts_on_linux_with_the_cgroups_backend**: on Linux,
/// `StartSession(sandbox=true)` runs the runner under the rootless cgroups backend, returns empty
/// LiveKit fields, and persists `sandbox: true` metadata. Requires a host with unprivileged user
/// namespaces (the Linux analogue of the macOS Seatbelt tests above).
///
/// NOTE for green: once Linux is supported, `start_session_sandbox_unsupported_on_non_darwin` must
/// be re-gated to exclude linux (e.g. `cfg(not(any(target_os = "macos", target_os = "linux")))`).
#[cfg(target_os = "linux")]
#[tokio::test]
async fn sandboxed_claude_cli_starts_on_linux_with_the_cgroups_backend() {
    if !tddy_sandbox_cgroups::unprivileged_userns_available() {
        eprintln!(
            "SKIP: host forbids unprivileged user namespaces (cannot create the sandbox here)"
        );
        return;
    }

    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config) = write_config();
    let service = minimal_service(config, sessions_tmp.path().to_path_buf()).with_coding_agents(
        tddy_session_lifecycle::test_util::coding_agents_with_binaries(
            tddy_actions::testing::a_tool_host_with_envs_on(std::sync::Arc::new(tddy_fs::DiskFs)),
            &[("claude", &stub)],
        ),
    );

    // When
    let resp = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect("sandbox StartSession must succeed on linux with the cgroups backend");
    let inner = resp.into_inner();

    // Then
    assert!(
        inner.livekit_room.is_empty() && inner.livekit_url.is_empty(),
        "sandboxed claude-cli must not allocate LiveKit"
    );
    let session_dir = sessions_tmp.path().join("sessions").join(&inner.session_id);
    let meta =
        read_session_metadata_on(&tddy_fs::DiskFs, &session_dir).expect(".session.yaml must exist");
    assert_eq!(meta.sandbox, Some(true));
    assert_eq!(meta.session_type.as_deref(), Some("claude-cli"));
    assert!(meta.pid.is_some());
    assert!(process_is_alive(meta.pid.unwrap()));
}

/// **sandboxed_claude_cli_connect_session_returns_empty_livekit**: `ConnectSession` for a sandboxed
/// session returns empty LiveKit credentials.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn sandboxed_claude_cli_connect_session_returns_empty_livekit() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config) = write_config();
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    let session_id = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect("StartSession")
        .into_inner()
        .session_id;

    // When
    let connect = service
        .connect_session(Request::direct(ConnectSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.clone(),
        }))
        .await
        .expect("ConnectSession must succeed")
        .into_inner();

    // Then
    assert!(connect.livekit_room.is_empty());
    assert!(connect.livekit_url.is_empty());
    assert!(connect.livekit_server_identity.is_empty());
}

/// **sandboxed_claude_cli_terminal_io_round_trips**: daemon bridges PTY output from the sandbox
/// runner and accepts keystrokes via `SendSandboxInput`.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn sandboxed_claude_cli_terminal_io_round_trips() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config) = write_config();
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    let session_id = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect("StartSession")
        .into_inner()
        .session_id;

    // When — stream terminal output
    let stream_resp = service
        .terminal_session_service()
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
        .expect("stream_terminal_output must succeed for sandbox session");
    let mut stream = stream_resp.into_inner();

    let terminal_capture = tokio::time::timeout(Duration::from_secs(30), async {
        let mut saw_argv = false;
        let mut saw_mcp_allowlist = false;
        while let Some(Ok(msg)) = stream.next().await {
            let text = String::from_utf8_lossy(&msg.data);
            if text.contains("ARGV:") {
                saw_argv = true;
            }
            if text.contains("--allowedTools")
                && text.contains("mcp__tddy-tools__Read")
                && text.contains("--mcp-config")
                && text.contains("--permission-prompt-tool")
            {
                saw_mcp_allowlist = true;
            }
            if saw_argv && saw_mcp_allowlist {
                break;
            }
        }
        (saw_argv, saw_mcp_allowlist)
    })
    .await
    .unwrap_or((false, false));

    // Then
    assert!(
        terminal_capture.0,
        "terminal stream must include stub claude PTY output"
    );
    assert!(
        terminal_capture.1,
        "stub claude argv must include MCP allowlist flags (mcp__tddy-tools__Read, --mcp-config)"
    );
}

/// **sandboxed_claude_cli_tool_exec_via_ipc_reads_host_worktree**: tool IPC inside the sandbox
/// forwards `Read` to the daemon, which executes against the host git worktree.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn sandboxed_claude_cli_tool_exec_via_ipc_reads_host_worktree() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    std::fs::write(repo_dir.path().join("README.md"), "host-worktree-contents").unwrap();
    let git_env = [
        ("GIT_AUTHOR_NAME", "Test"),
        ("GIT_AUTHOR_EMAIL", "t@t.com"),
        ("GIT_COMMITTER_NAME", "Test"),
        ("GIT_COMMITTER_EMAIL", "t@t.com"),
    ];
    for args in [
        &["add", "README.md"][..],
        &["commit", "-m", "add readme"][..],
    ] {
        let mut cmd = tddy_workspace_bins::git_stub::command();
        cmd.args(args).current_dir(repo_dir.path());
        for (k, v) in git_env {
            cmd.env(k, v);
        }
        cmd.output().expect("git commit README for worktree");
    }
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub = write_echo_argv_script(repo_dir.path());
    let (_cfg_dir, config) = write_config();
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);

    let session_id = service
        .start_session(Request::direct(sandbox_start_request()))
        .await
        .expect("StartSession")
        .into_inner()
        .session_id;

    let tool_ipc = tddy_sandbox::SandboxSpec::short_ipc_socket_path(&tddy_fs::DiskFs, &session_id);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while !tool_ipc.exists() {
        if tokio::time::Instant::now() >= deadline {
            panic!("tool IPC socket never appeared at {}", tool_ipc.display());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // When — invoke Read via the same IPC path MCP uses in the sandbox
    std::env::set_var("TDDY_SANDBOX_TOOL_IPC", &tool_ipc);
    let args = serde_json::json!({
        "path": "README.md"
    });
    let raw = tddy_session_tool_client::dispatch_session_tool("Read", args).await;

    // Then — dispatch_session_tool returns tool result JSON directly on success
    let result: serde_json::Value = serde_json::from_str(&raw).expect("valid tool result json");
    assert_eq!(
        result.get("content").and_then(|v| v.as_str()),
        Some("host-worktree-contents"),
        "Read must return host worktree file contents, got: {result}"
    );
}

/// **sandboxed_claude_cli_start_wires_specialized_agents_env_and_metadata**: a
/// `StartSession(sandbox=true, specialized_agents=["fastcontext"])` request threads the resolved
/// agent through to (a) the persisted `.session.yaml` and (b) the actual process env the spawned
/// runner exposes to the jailed `claude` process — proving the proto field → resolved YAML def →
/// `TDDY_SUBAGENT`/`TDDY_SUBAGENTS_JSON` env wiring end to end (see
/// docs/ft/coder/managed-codebase-subagents.md § Tool replacement).
///
/// Start gates on every specialized agent's endpoint being awake, so the agent def points at an
/// in-repo stub endpoint. Nothing outside the repo has to be running for this to pass.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn sandboxed_claude_cli_start_wires_specialized_agents_env_and_metadata() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().unwrap();
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let inference_endpoint = a_stub_http_endpoint_answering_ok().await;
    an_agent_def_pointing_fastcontext_at(sessions_tmp.path(), &inference_endpoint.base_url());
    let stub = write_echo_argv_and_subagent_env_script(repo_dir.path());
    let (_cfg_dir, config) = write_config_with_fast_agent_warmup();
    let stub_bin = a_stub_bin_with_tddy_tools(sessions_tmp.path());
    let service =
        a_service_with_coding_agents(config, sessions_tmp.path().to_path_buf(), stub_bin, &stub);
    let request = StartSessionRequest {
        specialized_agents: vec!["fastcontext".to_string()],
        ..sandbox_start_request()
    };

    // When
    let resp = service
        .start_session(Request::direct(request))
        .await
        .expect("sandbox StartSession with specialized_agents must succeed on darwin");
    let inner = resp.into_inner();

    // Then — persisted metadata
    let session_dir = sessions_tmp.path().join("sessions").join(&inner.session_id);
    let meta =
        read_session_metadata_on(&tddy_fs::DiskFs, &session_dir).expect(".session.yaml must exist");
    let persisted_roster: Vec<&str> = meta.agents.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(persisted_roster, vec!["fastcontext"]);

    // Then — the jail's `tddy-tools` MCP server, which reads the roster, is given TDDY_SUBAGENT in
    // its env block (the agent process itself is given no `TDDY_*` variable)
    let stream_resp = service
        .terminal_session_service()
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
        .expect("stream_terminal_output must succeed for sandbox session");
    let mut stream = stream_resp.into_inner();

    let launched_argv = tokio::time::timeout(Duration::from_secs(30), async {
        let mut text = String::new();
        while let Some(Ok(msg)) = stream.next().await {
            text.push_str(&String::from_utf8_lossy(&msg.data));
            if let Some(line) = text
                .lines()
                .find(|line| line.starts_with("ARGV: ") && line.contains("claude-mcp-config.json"))
            {
                return Some(line.to_string());
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
    .expect("the jailed agent must report the argv it was launched with");
    let mcp_config_path = launched_argv
        .split_whitespace()
        .skip_while(|arg| *arg != "--mcp-config")
        .nth(1)
        .expect("the jailed agent must be given --mcp-config");
    let mcp_config: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(mcp_config_path).expect("the MCP config the agent was given"),
    )
    .expect("the MCP config is JSON");
    assert_eq!(
        mcp_config["mcpServers"]["tddy-tools"]["env"]["TDDY_SUBAGENT"],
        serde_json::json!("fastcontext"),
        "the tddy-tools MCP server env must include TDDY_SUBAGENT=fastcontext: {mcp_config}"
    );
}
