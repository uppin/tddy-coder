//! End-to-end acceptance suite for cross-session and cross-project failure isolation
//! (`#session-isolation` 5/5, queue `n111`), exercising `n1` (`env-session-source`),
//! `n2` (`sweep-dead-pointers`), and `n4` (`home-session-pointer`) together over `runtime::build`
//! and the compiled workspace binary.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tddy_core::session_pointer::{
    prepend_path_entry, write_session_tools_wrapper_on, SessionPointer, SessionPointerOwner,
    SESSION_POINTER_FILENAME, SESSION_TOOLS_BIN_SUBDIR,
};
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::process::{Child, ChildStdin, ChildStdout};

const IO_TIMEOUT: Duration = Duration::from_secs(5);

async fn a_free_tcp_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available");
    listener
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}

fn a_daemon_config_over(data_dir: &Path, web_port: u16) -> DaemonConfig {
    let yaml = format!(
        r#"
listen:
  web_port: {web_port}
  web_host: 127.0.0.1
tddy_data_dir: {data_dir}
github:
  stub: true
"#,
        data_dir = data_dir.display(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture did not parse")
}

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

fn a_pointer(repo_dir: &Path, socket: &Path, owner: Option<SessionPointerOwner>) -> SessionPointer {
    SessionPointer {
        socket: Some(socket.to_path_buf()),
        repo_dir: repo_dir.to_path_buf(),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::new(),
        owner,
    }
}

fn write_pointer(path: &Path, pointer: &SessionPointer) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(path, serde_json::to_vec(pointer).expect("encode pointer"))
        .expect("write pointer");
}

fn spawn_mcp_in(bin: &Path, cwd: &Path, env: &[(&str, &str)]) -> Child {
    let mut cmd = tokio::process::Command::new(bin);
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
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.spawn().expect("spawn MCP binary")
}

async fn send_json_line(stdin: &mut ChildStdin, message: Value) {
    let mut line = message.to_string();
    line.push('\n');
    tokio::time::timeout(IO_TIMEOUT, stdin.write_all(line.as_bytes()))
        .await
        .expect("write stdin timed out")
        .expect("write stdin");
}

async fn read_json_line(stdout: &mut BufReader<ChildStdout>) -> Value {
    let mut line = String::new();
    let n = tokio::time::timeout(IO_TIMEOUT, stdout.read_line(&mut line))
        .await
        .expect("read stdout timed out")
        .expect("read stdout");
    assert!(n > 0, "MCP process closed stdout before replying");
    serde_json::from_str(&line).unwrap_or_else(|e| panic!("invalid JSON-RPC line {line:?}: {e}"))
}

async fn initialize_mcp(stdin: &mut ChildStdin, stdout: &mut BufReader<ChildStdout>) -> Value {
    send_json_line(
        stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "session-isolation-test", "version": "0.1.0"}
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
    received: Arc<Mutex<Vec<Value>>>,
}

#[async_trait::async_trait]
impl tddy_rpc::RpcService for ARecordingListener {
    async fn handle_rpc(
        &self,
        _service: &str,
        _method: &str,
        message: &tddy_rpc::RpcMessage,
    ) -> tddy_rpc::RpcResult {
        let body: Value = serde_json::from_slice(&message.payload).unwrap_or(Value::Null);
        let goal = body["goal"].clone();
        self.received.lock().expect("received").push(goal.clone());
        let answer = json!({ "status": "ok", "goal": goal });
        tddy_rpc::RpcResult::Unary(Ok(answer.to_string().into_bytes()))
    }
}

#[tokio::test]
async fn daemon_restart_sweeps_dead_pointers_across_projects_despite_a_corrupt_sibling_and_keeps_live_sessions(
) {
    // Given — a data dir simulating a multi-project Desktop relaunch: dead pointers for Project A
    // and Project B, a corrupt sibling session pointer, and a live sibling session pointer
    let data_dir = tempfile::tempdir().expect("data dir");
    let dead = an_exited_process_on_this_host();
    let live = SessionPointerOwner::this_process();

    let project_a_dead = data_dir
        .path()
        .join("sessions/proj-a-dead")
        .join(SESSION_POINTER_FILENAME);
    let corrupt_sibling = data_dir
        .path()
        .join("sessions/proj-a-corrupt")
        .join(SESSION_POINTER_FILENAME);
    let project_b_dead = data_dir
        .path()
        .join("sessions/proj-b-dead/context")
        .join(SESSION_POINTER_FILENAME);
    let project_b_live = data_dir
        .path()
        .join("sessions/proj-b-live")
        .join(SESSION_POINTER_FILENAME);

    write_pointer(
        &project_a_dead,
        &a_pointer(
            Path::new("/srv/proj-a"),
            Path::new("/run/a.sock"),
            Some(dead.clone()),
        ),
    );
    std::fs::create_dir_all(corrupt_sibling.parent().unwrap()).expect("corrupt dir");
    std::fs::write(&corrupt_sibling, "{ corrupt json").expect("write corrupt");
    write_pointer(
        &project_b_dead,
        &a_pointer(
            Path::new("/srv/proj-b"),
            Path::new("/run/b-dead.sock"),
            Some(dead),
        ),
    );
    write_pointer(
        &project_b_live,
        &a_pointer(
            Path::new("/srv/proj-b"),
            Path::new("/run/b-live.sock"),
            Some(live),
        ),
    );

    // When — the daemon restarts over that data dir
    let _runtime = runtime::build(
        a_daemon_config_over(data_dir.path(), a_free_tcp_port().await),
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("daemon runtime builds");

    // Then — both dead pointers across both projects are cleared despite the corrupt sibling,
    // while the corrupt and live sibling pointers stay intact
    assert!(
        !project_a_dead.exists(),
        "dead pointer in Project A must be swept"
    );
    assert!(
        !project_b_dead.exists(),
        "dead split-context pointer in Project B must be swept"
    );
    assert!(
        corrupt_sibling.exists(),
        "corrupt sibling pointer must be preserved rather than silently deleted"
    );
    assert!(
        project_b_live.exists(),
        "live sibling pointer in Project B must be preserved"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn project_home_mcp_server_is_isolated_from_dead_and_live_legacy_pointers_in_the_parent_repo()
{
    // Given — the compiled workspace binary and a parent repo with a nested project-home directory
    let bin = tddy_workspace_bins::built_workspace_bin("tddy-tools");
    let parent_repo = tempfile::tempdir().expect("parent repo");
    let home_dir = parent_repo.path().join(".worktrees/baker/homes/home-01");
    std::fs::create_dir_all(&home_dir).expect("home dir");
    let legacy_pointer = parent_repo.path().join(".tddy/session.json");
    std::fs::create_dir_all(legacy_pointer.parent().unwrap()).expect(".tddy");
    let agent_socket = home_dir.join("agent-tools.sock");

    // Case 1: dead-owner legacy `.tddy/session.json` in the parent repo
    let dead = an_exited_process_on_this_host();
    std::fs::write(
        &legacy_pointer,
        json!({
            "socket": "/run/tddy/dead-parent.sock",
            "repo_dir": parent_repo.path().to_string_lossy(),
            "owner": { "pid": dead.pid, "host": dead.host },
        })
        .to_string(),
    )
    .expect("write dead legacy pointer");

    let mut child_dead = spawn_mcp_in(
        &bin,
        &home_dir,
        &[
            ("TDDY_REMOTE_SESSION_ID", "home-01"),
            (
                "TDDY_REMOTE_DAEMON_SOCKET",
                agent_socket.to_str().expect("utf8 path"),
            ),
        ],
    );
    let mut stdin_dead = child_dead.stdin.take().expect("stdin");
    let mut stdout_dead = BufReader::new(child_dead.stdout.take().expect("stdout"));
    let init_dead = initialize_mcp(&mut stdin_dead, &mut stdout_dead).await;
    let _ = child_dead.kill().await;
    assert!(
        init_dead["result"]["protocolVersion"].is_string(),
        "MCP server must initialize despite a dead legacy parent pointer, got: {init_dead}"
    );

    // Case 2: live-owned legacy `.tddy/session.json` in the parent repo
    let sockets = tempfile::tempdir().expect("sockets");
    let live_socket = sockets.path().join("parent-live.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&live_socket).expect("bind socket");
    let live = SessionPointerOwner::this_process();
    std::fs::write(
        &legacy_pointer,
        json!({
            "socket": live_socket.to_string_lossy(),
            "repo_dir": parent_repo.path().to_string_lossy(),
            "owner": { "pid": live.pid, "host": live.host },
        })
        .to_string(),
    )
    .expect("write live legacy pointer");

    let mut child_live = spawn_mcp_in(
        &bin,
        &home_dir,
        &[
            ("TDDY_REMOTE_SESSION_ID", "home-01"),
            (
                "TDDY_REMOTE_DAEMON_SOCKET",
                agent_socket.to_str().expect("utf8 path"),
            ),
        ],
    );
    let mut stdin_live = child_live.stdin.take().expect("stdin");
    let mut stdout_live = BufReader::new(child_live.stdout.take().expect("stdout"));
    let _ = initialize_mcp(&mut stdin_live, &mut stdout_live).await;
    send_json_line(
        &mut stdin_live,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "approval_prompt",
                "arguments": {
                    "tool_name": "Write",
                    "input": { "file_path": parent_repo.path().join("outside.txt").to_string_lossy() }
                }
            }
        }),
    )
    .await;
    let reply = read_json_line(&mut stdout_live).await;
    let _ = child_live.kill().await;

    let text = reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    let decision: Value = serde_json::from_str(text)
        .unwrap_or_else(|e| panic!("expected JSON decision in approval_prompt reply {reply}: {e}"));
    assert_eq!(
        decision["behavior"].as_str(),
        Some("deny"),
        "project-home MCP must not adopt the parent repo's TDDY_REPO_DIR; decision={decision}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_sessions_in_the_same_repo_reach_only_their_own_sockets_with_no_repo_pointer_files() {
    // Given — one shared repo checkout and two independent sessions under `<tddy_home>`, each with
    // its own Unix listener, `<session_dir>/session.json`, and `<session_dir>/bin/tddy-tools`
    let bin = tddy_workspace_bins::built_workspace_bin("tddy-tools");
    let shared_repo = tempfile::tempdir().expect("shared repo");
    let tddy_home = tempfile::tempdir().expect("tddy home");
    let sockets = tempfile::tempdir().expect("sockets");

    let spawn_listener = |sock: PathBuf| {
        let listener = tokio::net::UnixListener::bind(&sock).expect("bind socket");
        let rec = ARecordingListener::default();
        let handle = {
            let rec = rec.clone();
            tokio::spawn(async move {
                let (stream, _) = listener.accept().await.expect("accept");
                let (reader, writer) = stream.into_split();
                let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                    reader,
                    writer,
                    rec,
                    tddy_rpc::RequestTransport::UnixSocket,
                );
                endpoint.run().await;
            })
        };
        (rec, handle)
    };

    let sock_a = sockets.path().join("sess-a.sock");
    let sock_b = sockets.path().join("sess-b.sock");
    let (rec_a, srv_a) = spawn_listener(sock_a.clone());
    let (rec_b, srv_b) = spawn_listener(sock_b.clone());

    let owner = SessionPointerOwner::this_process();
    let prepare_session = |id: &str, sock: &Path| -> PathBuf {
        let dir = tddy_home.path().join("sessions").join(id);
        std::fs::create_dir_all(&dir).expect("session dir");
        let pointer = dir.join(SESSION_POINTER_FILENAME);
        write_pointer(
            &pointer,
            &a_pointer(shared_repo.path(), sock, Some(owner.clone())),
        );
        let bin_dir = dir.join(SESSION_TOOLS_BIN_SUBDIR);
        write_session_tools_wrapper_on(&tddy_fs_testing::DiskFs, &bin_dir, &bin, &pointer)
            .expect("write session wrapper");
        bin_dir
    };

    let bin_a = prepare_session("sess-a", &sock_a);
    let bin_b = prepare_session("sess-b", &sock_b);

    let run_submit = |bin_dir: PathBuf, repo: PathBuf, payload: String| {
        tokio::task::spawn_blocking(move || {
            let base_path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
            let mut env = vec![("PATH".to_string(), base_path)];
            prepend_path_entry(&mut env, &bin_dir);
            let path_val = env.into_iter().find(|(k, _)| k == "PATH").unwrap().1;
            let mut cmd = std::process::Command::new("/bin/sh");
            for (name, _) in std::env::vars() {
                if name.starts_with("TDDY_") {
                    cmd.env_remove(name);
                }
            }
            cmd.current_dir(&repo)
                .env("PATH", path_val)
                .args([
                    "-c",
                    "tddy-tools submit --goal plan --data \"$1\"",
                    "--",
                    &payload,
                ])
                .output()
                .expect("run session wrapper")
        })
    };

    // When — both sessions run bare `tddy-tools submit` from the same repo checkout
    let (out_a, out_b) = tokio::join!(
        run_submit(
            bin_a,
            shared_repo.path().to_path_buf(),
            r##"{"goal":"plan","prd":"# Session A\n\n## Summary\nA","todo":"- [ ] A"}"##
                .to_string(),
        ),
        run_submit(
            bin_b,
            shared_repo.path().to_path_buf(),
            r##"{"goal":"plan","prd":"# Session B\n\n## Summary\nB","todo":"- [ ] B"}"##
                .to_string(),
        ),
    );
    let out_a = out_a.expect("session A ran");
    let out_b = out_b.expect("session B ran");
    srv_a.abort();
    srv_b.abort();

    // Then — each listener received strictly its own submit and zero `.tddy/session.json` exists
    // in the shared repo checkout
    assert_eq!(
        (
            out_a.status.code(),
            rec_a.received.lock().expect("a").clone()
        ),
        (Some(0), vec![Value::String("plan".to_string())]),
        "session A stderr={}",
        String::from_utf8_lossy(&out_a.stderr)
    );
    assert_eq!(
        (
            out_b.status.code(),
            rec_b.received.lock().expect("b").clone()
        ),
        (Some(0), vec![Value::String("plan".to_string())]),
        "session B stderr={}",
        String::from_utf8_lossy(&out_b.stderr)
    );
    assert!(
        !shared_repo.path().join(".tddy/session.json").exists(),
        "shared repo must never contain .tddy/session.json"
    );
}
