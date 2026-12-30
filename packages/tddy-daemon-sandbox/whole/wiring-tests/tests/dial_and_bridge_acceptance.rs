//! `dial_and_bridge` against a directly spawned runner, over the runner's real host relay.

#![cfg(unix)]

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex as StdMutex};

use tddy_daemon_sandbox::sandbox_session::dial_and_bridge;
use tddy_subagent_worktree_api::api::conversation_call::{
    BoxFuture, ConversationCallRefused, ConversationCalls, PreparedCall,
};
use tddy_task::TerminalCapture;
use tokio::sync::{broadcast, mpsc};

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

/// **dial_and_bridge_drives_run_host_relay_over_a_stdio_sandbox_client**: `dial_and_bridge`
/// must dial the runner via `StdioSandboxClient` — not the tonic `SandboxServiceClient` — so
/// it works against a directly spawned (unsandboxed) `tddy-sandbox-runner --stdio`, with no
/// gRPC socket or port anywhere. `sandbox_session_stdio_acceptance.rs` proves the same
/// function through a real Seatbelt jail with a real tool-call round trip; this unit-level
/// test isolates `dial_and_bridge`'s own dial/bridge/subscribe wiring, mirroring
/// `sandbox_runner_stdio_acceptance.rs`'s "usage-error-as-deterministic-PTY-output" technique
/// so no jail, tool-IPC socket, or real Claude binary is needed.
#[tokio::test]
async fn dial_and_bridge_drives_run_host_relay_over_a_stdio_sandbox_client() {
    let _ = tddy_daemon_sandbox::install_stdio_framing(tddy_stdio_testing::framing());
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    let _ = tddy_daemon_sandbox::install_exec_tools(std::sync::Arc::new(
        tddy_tool_engine::EngineExecTools,
    ));
    // Given a directly spawned (unsandboxed) tddy-sandbox-runner --stdio
    let runner = sandbox_runner_binary();
    assert!(runner.exists(), "build tddy-sandbox-runner first");

    let tmp = tempfile::tempdir().unwrap();
    let context_dir = tmp.path().join("context");
    std::fs::create_dir_all(&context_dir).unwrap();

    let child = Command::new(&runner)
        .env_clear()
        .args([
            "--session-id",
            "dial-and-bridge-unit",
            "--context-dir",
            context_dir.to_str().unwrap(),
            "--tool-ipc-socket",
            tmp.path().join("tool_ipc.sock").to_str().unwrap(),
            "--tddy-tools-path",
            "/bin/sleep",
            "--ready-marker",
            tmp.path().join("sandbox.ready").to_str().unwrap(),
            "--exec-plan",
            tddy_sandbox_fixtures::write_exec_plan(
                tmp.path(),
                &["/bin/sleep", "--model", "claude-opus-4-8"],
            )
            .to_str()
            .unwrap(),
            "--stdio",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn tddy-sandbox-runner directly");

    let mut handle = tddy_sandbox_api::api::SandboxHandle::new(
        child,
        tmp.path().join("profile.sb"),
        tmp.path().join("unused.grpc.sock"),
        tmp.path().join("sandbox.ready"),
    );

    // When driving the production dial_and_bridge over its piped stdio, with the terminal
    // output subscription held before the call so we can observe the relay's own PTY-poll
    // loop deliver something
    let (stdout_tx, mut stdout_rx) = broadcast::channel(16);
    let capture = Arc::new(StdMutex::new(TerminalCapture::new()));
    let (_stdin_tx, stdin_rx) = mpsc::unbounded_channel();
    let task_registry = Arc::new(tddy_task::TaskRegistry::default());

    // No wall-clock budget: the call ends when the bridge is up, and a dead runner ends
    // it faster — its stdio EOF makes the dial fail with an error. Under heavy parallel
    // load a timed wait fails exactly when the machine is busiest; the Bazel test
    // timeout is the only backstop.
    dial_and_bridge(
        "dial-and-bridge-unit",
        tmp.path().join("worktree"),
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
        Arc::new(tddy_sandbox_runner_api::api::NullRpcHandler),
    )
    .await
    .expect("dial_and_bridge over stdio");

    // Then terminal output eventually arrives — `/bin/sleep` rejects the claude-style flags
    // it was invoked with and writes a usage error to its controlling PTY; that real output
    // reaching us here is the deterministic proof that dial_and_bridge actually dialed and
    // subscribed over stdio (a tonic dial would have failed immediately: no gRPC socket or
    // port exists anywhere in this test).
    // Likewise the output wait: `recv()` returns when the relay delivers, and a closed
    // broadcast (the bridge gone) ends it with `Closed` instead of hanging.
    let chunk = stdout_rx
        .recv()
        .await
        .expect("terminal broadcast channel closed");
    assert!(!chunk.is_empty(), "expected non-empty terminal output");

    handle.child_mut().kill().ok();
    handle.child_mut().wait().ok();
}
