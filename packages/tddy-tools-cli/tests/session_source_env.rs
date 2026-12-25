//! Integration: `tddy-tools` takes its session from `--session-file` or session-naming
//! environment variables (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`,
//! `TDDY_SOCKET`) without reading or adopting another session's `.tddy/session.json`.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tddy_core::session_pointer::SessionPointerOwner;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};

const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// A process on this host that has exited and been reaped.
fn an_exited_process_on_this_host() -> SessionPointerOwner {
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    child.wait().expect("reap");
    SessionPointerOwner {
        pid,
        host: SessionPointerOwner::this_process().host,
    }
}

/// A parent checkout holding a `.tddy/session.json` and a nested project-home worktree beneath it
/// that carries no pointer of its own.
struct AParentRepoWithNestedHome {
    root: tempfile::TempDir,
}

impl AParentRepoWithNestedHome {
    fn holding_pointer(pointer: Value) -> Self {
        let root = tempfile::tempdir().expect("parent repo");
        std::fs::create_dir_all(root.path().join(".tddy")).expect(".tddy");
        std::fs::write(root.path().join(".tddy/session.json"), pointer.to_string())
            .expect("write parent pointer");
        let home = root.path().join(".worktrees/baker/homes/home-01a242ac");
        std::fs::create_dir_all(&home).expect("nested home dir");
        Self { root }
    }

    fn repo_dir(&self) -> &Path {
        self.root.path()
    }

    fn home_dir(&self) -> PathBuf {
        self.root
            .path()
            .join(".worktrees/baker/homes/home-01a242ac")
    }
}

/// Spawn the compiled `tddy-tools --mcp` binary in `cwd` with all inherited `TDDY_*` removed and
/// only `env` applied.
fn spawn_mcp_in(cwd: &Path, env: &[(&str, &str)]) -> Child {
    let mut cmd = tokio::process::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    for (name, _) in std::env::vars() {
        if name.starts_with("TDDY_") {
            cmd.env_remove(name);
        }
    }
    cmd.current_dir(cwd)
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd.spawn().expect("spawn tddy-tools --mcp")
}

async fn send_json_line(stdin: &mut ChildStdin, message: Value) {
    let mut line = message.to_string();
    line.push('\n');
    tokio::time::timeout(IO_TIMEOUT, stdin.write_all(line.as_bytes()))
        .await
        .expect("write to tddy-tools stdin timed out")
        .expect("write to tddy-tools stdin");
}

async fn read_json_line(stdout: &mut BufReader<ChildStdout>) -> Value {
    let mut line = String::new();
    let n = tokio::time::timeout(IO_TIMEOUT, stdout.read_line(&mut line))
        .await
        .expect("read from tddy-tools stdout timed out")
        .expect("read from tddy-tools stdout");
    assert!(
        n > 0,
        "tddy-tools --mcp closed stdout before answering the MCP handshake"
    );
    serde_json::from_str(&line).unwrap_or_else(|e| panic!("invalid JSON-RPC line {line:?}: {e}"))
}

async fn initialize_mcp_session(
    stdin: &mut ChildStdin,
    stdout: &mut BufReader<ChildStdout>,
) -> Value {
    send_json_line(
        stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "session-source-env-test", "version": "0.1.0"}
            }
        }),
    )
    .await;
    let init = read_json_line(stdout).await;
    send_json_line(
        stdin,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;
    init
}

#[derive(Clone, Default)]
struct ARecordingListener {
    received: Arc<Mutex<Vec<(String, Value)>>>,
}

#[async_trait::async_trait]
impl tddy_rpc::RpcService for ARecordingListener {
    async fn handle_rpc(
        &self,
        _service: &str,
        method: &str,
        message: &tddy_rpc::RpcMessage,
    ) -> tddy_rpc::RpcResult {
        let body: Value = serde_json::from_slice(&message.payload).unwrap_or(Value::Null);
        let goal = body["goal"].clone();
        self.received
            .lock()
            .expect("received")
            .push((method.to_string(), body));
        let answer = json!({ "status": "ok", "goal": goal });
        tddy_rpc::RpcResult::Unary(Ok(answer.to_string().into_bytes()))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_server_with_remote_env_starts_despite_a_dead_owner_pointer_above_cwd() {
    // Given — a parent repo carrying a dead-owner `.tddy/session.json` and a project-home worktree
    // beneath it whose MCP server receives its own `TDDY_REMOTE_*` environment
    let gone = an_exited_process_on_this_host();
    let repo = AParentRepoWithNestedHome::holding_pointer(json!({
        "socket": "/run/tddy/dead-parent.sock",
        "repo_dir": "/srv/baker",
        "owner": { "pid": gone.pid, "host": gone.host },
    }));
    let agent_socket = repo.home_dir().join("unused-agent-tools.sock");

    // When — `tddy-tools --mcp` starts in the nested home directory with `TDDY_REMOTE_*` set
    let mut child = spawn_mcp_in(
        &repo.home_dir(),
        &[
            ("TDDY_REMOTE_SESSION_ID", "01a242ac-home"),
            (
                "TDDY_REMOTE_DAEMON_SOCKET",
                agent_socket.to_str().expect("utf8 path"),
            ),
        ],
    );
    let mut stdin = child.stdin.take().expect("child stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("child stdout"));
    let init = initialize_mcp_session(&mut stdin, &mut stdout).await;
    let _ = child.kill().await;

    // Then — the MCP server completes `initialize` instead of crashing on the dead parent pointer
    assert!(
        init["result"]["protocolVersion"].is_string(),
        "expected a valid MCP initialize result, got: {init}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_server_with_remote_env_does_not_adopt_a_live_ancestor_pointers_repo_dir() {
    // Given — a live-owned `.tddy/session.json` in the parent repo naming a live socket and
    // `repo_dir = <parent_repo>`
    let sockets = tempfile::tempdir().expect("sockets");
    let live_socket = sockets.path().join("parent-session.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&live_socket).expect("bind live socket");
    let live_owner = SessionPointerOwner::this_process();
    let repo_dir_tmp = tempfile::tempdir().expect("repo placeholder");
    let repo = AParentRepoWithNestedHome::holding_pointer(json!({
        "socket": live_socket.to_string_lossy(),
        "repo_dir": repo_dir_tmp.path().to_string_lossy(),
        "owner": { "pid": live_owner.pid, "host": live_owner.host },
        "notify": {
            "TDDY_SESSION_ID": "foreign-parent-session",
            "TDDY_HOOK_TOKEN": "foreign-hook-token"
        }
    }));
    let target_in_parent_repo = repo_dir_tmp.path().join("secret.txt");
    let agent_socket = repo.home_dir().join("home-agent-tools.sock");

    // When — `tddy-tools --mcp` starts in the nested home dir with its own `TDDY_REMOTE_*` env
    // (no `TDDY_REPO_DIR`) and asks `approval_prompt` to Write into the parent repo
    let mut child = spawn_mcp_in(
        &repo.home_dir(),
        &[
            ("TDDY_REMOTE_SESSION_ID", "01a242ac-home"),
            (
                "TDDY_REMOTE_DAEMON_SOCKET",
                agent_socket.to_str().expect("utf8 path"),
            ),
        ],
    );
    let mut stdin = child.stdin.take().expect("child stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("child stdout"));
    let _ = initialize_mcp_session(&mut stdin, &mut stdout).await;
    send_json_line(
        &mut stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "approval_prompt",
                "arguments": {
                    "tool_name": "Write",
                    "input": { "file_path": target_in_parent_repo.to_string_lossy() }
                }
            }
        }),
    )
    .await;
    let reply = read_json_line(&mut stdout).await;
    let _ = child.kill().await;

    // Then — the write is NOT pre-allowed because the parent pointer's `TDDY_REPO_DIR` was never adopted
    let text = reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    let decision: Value = serde_json::from_str(text)
        .unwrap_or_else(|e| panic!("expected JSON decision in approval_prompt reply {reply}: {e}"));
    assert_eq!(
        decision["behavior"].as_str(),
        Some("deny"),
        "must not pre-allow Write into parent pointer's TDDY_REPO_DIR; decision={decision}"
    );
    assert!(
        repo.repo_dir().join(".tddy/session.json").exists(),
        "test fixture pointer stayed intact"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_with_explicit_session_file_reaches_the_named_session_and_refuses_a_missing_file() {
    // Given — a recording session listener and a pointer file stored outside the working directory
    // (simulating `<tddy_home>/sessions/<id>/session.json`), plus an unrelated working directory
    let sockets = tempfile::tempdir().expect("sockets");
    let socket = sockets.path().join("toolcall.sock");
    let listener = tokio::net::UnixListener::bind(&socket).expect("bind");
    let session = ARecordingListener::default();
    let server = {
        let session = session.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (reader, writer) = stream.into_split();
            let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                reader,
                writer,
                session,
                tddy_rpc::RequestTransport::UnixSocket,
            );
            endpoint.run().await;
        })
    };
    let tddy_home = tempfile::tempdir().expect("tddy home");
    let pointer_file = tddy_home.path().join("session.json");
    let owner = SessionPointerOwner::this_process();
    std::fs::write(
        &pointer_file,
        json!({
            "socket": socket.to_string_lossy(),
            "repo_dir": tddy_home.path().to_string_lossy(),
            "owner": { "pid": owner.pid, "host": owner.host },
        })
        .to_string(),
    )
    .expect("write pointer file");
    let unrelated_cwd = tempfile::tempdir().expect("unrelated cwd");
    let missing_file = tddy_home.path().join("does-not-exist.json");
    let payload =
        r##"{"goal":"plan","prd":"# PRD\n\n## Summary\nExplicit file","todo":"- [ ] Step 1"}"##;

    // When — running `tddy-tools --session-file <pointer_file> submit` and `--session-file <missing>`
    let (ok_output, missing_output) = tokio::task::spawn_blocking({
        let cwd = unrelated_cwd.path().to_path_buf();
        let pointer_file = pointer_file.clone();
        let missing_file = missing_file.clone();
        move || {
            let run = |file: &Path| {
                let mut cmd = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(
                    env!("CARGO_BIN_EXE_tddy-tools"),
                ));
                for (name, _) in std::env::vars() {
                    if name.starts_with("TDDY_") {
                        cmd.env_remove(name);
                    }
                }
                cmd.current_dir(&cwd)
                    .arg("--session-file")
                    .arg(file)
                    .args(["submit", "--goal", "plan", "--data", payload])
                    .output()
                    .expect("run tddy-tools submit")
            };
            (run(&pointer_file), run(&missing_file))
        }
    })
    .await
    .expect("cli runs completed");
    server.abort();

    // Then — the valid `--session-file` reaches the session, and the missing file exits 1 naming it
    let received: Vec<Value> = session
        .received
        .lock()
        .expect("received")
        .iter()
        .map(|(_, body)| body["goal"].clone())
        .collect();
    assert_eq!(
        (ok_output.status.code(), received),
        (Some(0), vec![Value::String("plan".to_string())]),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&ok_output.stdout),
        String::from_utf8_lossy(&ok_output.stderr)
    );
    let missing_stderr = String::from_utf8_lossy(&missing_output.stderr);
    assert_eq!(missing_output.status.code(), Some(1));
    assert!(
        missing_stderr.contains(&missing_file.display().to_string()),
        "expected missing path in stderr, got: {missing_stderr}"
    );
}
