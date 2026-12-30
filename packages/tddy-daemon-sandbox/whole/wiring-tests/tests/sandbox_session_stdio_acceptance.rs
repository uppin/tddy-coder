//! Acceptance: `tddy-daemon`'s real sandboxed-session lifecycle must drive
//! `tddy-sandbox-runner` entirely over `tddy-stdio` — not gRPC — for every real session (see
//! docs/dev/TODO.md, "Switch `tddy-daemon`'s real session lifecycle onto the stdio transport").
//!
//! `sandbox_stdio_seatbelt_acceptance.rs` already proves the lower-level primitives
//! (`bridge_sandbox_stdio`, `StdioSandboxClient`, `run_host_relay`) end-to-end through a real
//! Seatbelt jail, wired together by hand. This file goes one level higher: it drives the actual
//! production `sandbox_session::dial_and_bridge` — the exact function
//! `connection_service.rs`'s spawn/dial orchestration calls for every real session — and asserts
//! the daemon's own spawn argv no longer builds any gRPC control-channel flags.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tddy_sandbox_fixtures::write_exec_plan;

use tddy_daemon_sandbox::sandbox_session::{
    build_sandbox_runner_env, dial_and_bridge, pick_free_loopback_port, spawn_sandbox_runner,
    SandboxRunnerSpawn,
};
use tddy_subagent_worktree_api::api::conversation_call::{
    BoxFuture, ConversationCallRefused, ConversationCalls, PreparedCall,
};
use tokio::sync::{broadcast, mpsc};

const CALL_TIMEOUT: Duration = Duration::from_secs(8);

/// The conversation port for a test that runs no conversation.
struct NoConversationCalls;

impl ConversationCalls for NoConversationCalls {
    fn prepare<'a>(
        &'a self,
        _session_worktree: &'a std::path::Path,
        _session_id: &'a str,
        _conversation_id: &'a str,
        _tool_name: &'a str,
    ) -> BoxFuture<'a, Result<PreparedCall, ConversationCallRefused>> {
        Box::pin(async {
            Err(ConversationCallRefused::UnsafeId(
                "this test runs no conversation".into(),
            ))
        })
    }

    fn finish<'a>(
        &'a self,
        _session_worktree: &'a std::path::Path,
        _session_id: &'a str,
        _call: PreparedCall,
        result_json: &'a str,
    ) -> BoxFuture<'a, String> {
        Box::pin(async move { result_json.to_string() })
    }
}

fn sandbox_runner_binary() -> PathBuf {
    std::env::var_os("CARGO_BIN_EXE_tddy-sandbox-runner")
        .map(PathBuf::from)
        .unwrap_or_else(|| tddy_workspace_bins::workspace_bin("tddy-sandbox-runner"))
}

fn tools_binary() -> PathBuf {
    std::env::var_os("CARGO_BIN_EXE_tddy-tools")
        .map(PathBuf::from)
        .unwrap_or_else(|| tddy_workspace_bins::workspace_bin("tddy-tools"))
}

/// **real_daemon_session_drives_a_seatbelt_jailed_sandbox_runner_entirely_over_stdio**: spawns a
/// real Seatbelt jail with `tddy-sandbox-runner --stdio` and no gRPC flags anywhere in its argv,
/// then calls the production `dial_and_bridge` — the exact function
/// `connection_service.rs`'s spawn/dial orchestration calls for every real sandboxed session —
/// and dispatches a real `Read` tool call through it, exactly as an MCP tool call issued from
/// inside the jail would be. The real file content coming back (not a fake handler's marker
/// result, as the lower-level `run_host_relay` primitive test uses) proves the whole
/// daemon-session chain — `dial_and_bridge`'s own dial, the real `DaemonToolHandler`,
/// `tool_engine::execute_tool` — runs with zero gRPC on the control channel.
#[tokio::test]
async fn real_daemon_session_drives_a_seatbelt_jailed_sandbox_runner_entirely_over_stdio() {
    let _ = tddy_daemon_sandbox::install_stdio_framing(tddy_stdio_testing::framing());
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    let _ = tddy_daemon_sandbox::install_exec_tools(std::sync::Arc::new(
        tddy_tool_engine::EngineExecTools,
    ));
    // Given a worktree with a real file, and a Seatbelt-jailed sandbox-runner spawned with only
    // `--stdio` — no `--grpc-socket`/`--grpc-listen-port`/`--grpc-uds` anywhere in its argv
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    let egress = tmp.path().join("egress");
    std::fs::create_dir_all(project.join(".work").join("home")).unwrap();
    std::fs::create_dir_all(project.join(".work").join("tmp")).unwrap();
    std::fs::create_dir_all(project.join("context")).unwrap();
    std::fs::create_dir_all(&egress).unwrap();
    // Canonicalize once the dirs exist: TMPDIR is reached via the /tmp -> /private/tmp symlink,
    // and Seatbelt matches the socket bind path against the (canonical) SBPL rules — same
    // reasoning as `sandbox_stdio_seatbelt_acceptance.rs`.
    let project = std::fs::canonicalize(&project).unwrap();
    let egress = std::fs::canonicalize(&egress).unwrap();
    let scratch = project.join(".work");
    let context = project.join("context");
    let worktree = project.join("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join("README.md"), "hello from the real worktree\n").unwrap();

    let runner = sandbox_runner_binary();
    let tools = tools_binary();
    assert!(runner.exists(), "build tddy-sandbox-runner first");
    assert!(tools.exists(), "build tddy-tools first");

    // The agent must outlive the tool call below: the host stops collecting the jail's queued
    // frames once the pty command has exited (`SessionEnded`), because a dead agent has no tool
    // calls left to make. The exec plan names `/bin/sleep 600`, which stays alive until the test
    // kills the jail.

    let ready_marker = project.join("sandbox.ready");
    let tool_ipc_socket = project.join("tool_ipc.sock");
    let session_id = "daemon-stdio-session";
    let shim_port = pick_free_loopback_port().expect("egress shim port");
    let runner_argv = vec![
        runner.to_string_lossy().to_string(),
        "--session-id".into(),
        session_id.to_string(),
        "--context-dir".into(),
        context.to_string_lossy().to_string(),
        "--tool-ipc-socket".into(),
        tool_ipc_socket.to_string_lossy().to_string(),
        "--tddy-tools-path".into(),
        tools.to_string_lossy().to_string(),
        "--ready-marker".into(),
        ready_marker.to_string_lossy().to_string(),
        "--exec-plan".into(),
        write_exec_plan(&project, &["/bin/sleep", "600"])
            .to_string_lossy()
            .to_string(),
        "--egress-shim-port".into(),
        shim_port.to_string(),
        "--stdio".into(),
    ];

    let mut env = build_sandbox_runner_env(
        &scratch.join("home"),
        &scratch.join("tmp"),
        session_id,
        &tool_ipc_socket,
        &egress,
    );
    env.insert(
        "TDDY_SANDBOX_EGRESS_DIR".into(),
        egress.to_string_lossy().to_string(),
    );

    let profile_path = project.join("profile.sb");

    let mut handle = spawn_sandbox_runner(SandboxRunnerSpawn {
        project_root: project.clone(),
        scratch_dir: scratch,
        egress_dir: egress,
        profile_path,
        runner_argv,
        env,
        loopback_allow_ports: vec![shim_port],
        ipc_socket: None,
        mounts: vec![],
        host_home: None,
        cgroup: Default::default(),
        route: None,
        context_dir: Some(context.clone()),
        stdio: true,
    })
    .expect("spawn sandbox-runner");
    // The jail's whole process group goes when the test ends, on a failed assertion or a timeout
    // as much as on a pass: a runner left behind keeps its fake agent's ten-minute sleep alive.
    let _jail = TerminateJailOnDrop(handle.pid());

    let deadline = Duration::from_secs(15);
    let start = std::time::Instant::now();
    while start.elapsed() < deadline {
        if ready_marker.exists() {
            break;
        }
        if let Some(reason) = handle.try_exit_diagnostic() {
            panic!("sandbox child died before ready marker: {reason}");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(ready_marker.exists(), "ready marker must appear");

    // When driving the production `dial_and_bridge` over the jailed process's piped stdio — the
    // same call `connection_service.rs` makes for a real session, once switched off gRPC
    let (stdout_tx, _stdout_rx) = broadcast::channel(16);
    let capture = Arc::new(StdMutex::new(tddy_task::TerminalCapture::new()));
    let (_stdin_tx, stdin_rx) = mpsc::unbounded_channel();
    let task_registry = Arc::new(tddy_task::TaskRegistry::default());

    tokio::time::timeout(
        CALL_TIMEOUT,
        dial_and_bridge(
            session_id,
            worktree.clone(),
            Arc::new(NoConversationCalls),
            tddy_fs_testing::disk_fs(),
            &mut handle,
            task_registry,
            stdout_tx,
            capture,
            stdin_rx,
            Arc::new(Vec::new()),
            tmp.path().join("session"),
            Arc::new(tddy_daemon_kernel::AgentActivityHub::default()),
            // This test drives the terminal bridge and the tool relay, neither of which reaches a
            // host RPC — the roster and conversation calls the daemon's own handler serves are not
            // exercised here, so refusing them all is the accurate handler, not a stub.
            Arc::new(tddy_sandbox_runner::NullRpcHandler),
        ),
    )
    .await
    .expect("dial_and_bridge timed out")
    .expect("dial_and_bridge over stdio");

    // Then a real `Read` tool call, dispatched from inside the jail exactly as a real MCP tool
    // call would be, returns the actual worktree file content it was bridged to
    let ipc_result = tokio::time::timeout(
        CALL_TIMEOUT,
        tddy_session_tool_client::dispatch_via_sandbox_ipc(
            &tool_ipc_socket,
            "Read",
            &serde_json::json!({"path": "README.md"}),
        ),
    )
    .await
    .expect("tool dispatch timed out");

    let parsed: serde_json::Value = serde_json::from_str(&ipc_result).expect("valid json response");
    assert_eq!(
        parsed.get("content").and_then(|v| v.as_str()),
        Some("hello from the real worktree\n"),
        "expected the real worktree file content to round-trip through dial_and_bridge: {parsed}"
    );
}

/// Terminates a jail's process group — the runner and everything it started — when dropped.
struct TerminateJailOnDrop(u32);

impl Drop for TerminateJailOnDrop {
    fn drop(&mut self) {
        tddy_daemon_sandbox::sandbox_session::terminate_sandbox_process(self.0);
    }
}

/// **sandboxed_session_spawn_argv_carries_stdio_and_no_grpc_flags**: family-C spawn modules in
/// `tddy-agent-launch` must request the stdio transport and must never build gRPC flags.
/// `jail_launch.rs` builds the runner argv for every agent launched from its tool definition.
#[test]
fn sandboxed_session_spawn_argv_carries_stdio_and_no_grpc_flags() {
    let _ = tddy_daemon_sandbox::install_stdio_framing(tddy_stdio_testing::framing());
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    let sources = [
        include_str!("../../../../tddy-agent-launch/src/jail_launch.rs"),
        include_str!("../../../../tddy-agent-launch/src/svc_start_sandboxed_claude_cli_session.rs"),
        include_str!(
            "../../../../tddy-agent-launch/src/svc_start_sandboxed_cli_harness_session.rs"
        ),
        include_str!("../../../../tddy-agent-launch/src/svc_relaunch_sandboxed_runner.rs"),
    ];

    assert!(
        sources.iter().any(|src| src.contains("\"--stdio\"")),
        "sandbox-runner spawn argv must pass --stdio in one of the family-C spawn modules"
    );
    for src in sources {
        for grpc_flag in [
            "\"--grpc-socket\"",
            "\"--grpc-listen-port\"",
            "\"--grpc-uds\"",
        ] {
            assert!(
                !src.contains(grpc_flag),
                "sandbox spawn must not pass {grpc_flag} once switched to stdio"
            );
        }
    }
}
