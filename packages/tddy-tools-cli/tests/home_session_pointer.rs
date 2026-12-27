//! Acceptance: per-session `bin/tddy-tools` wrapper on `PATH` reaches its session from any
//! working directory with zero `TDDY_*` env vars, and `tddy-tools` ignores any `.tddy/session.json`
//! planted in `cwd` or a parent repository (`#session-isolation` 4/5).

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tddy_core::session_pointer::{
    prepend_path_entry, write_session_tools_wrapper_on, SessionPointerOwner,
    SESSION_POINTER_FILENAME, SESSION_TOOLS_BIN_SUBDIR,
};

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn per_session_wrapper_on_path_reaches_the_session_from_any_cwd_with_no_tddy_env() {
    // Given — a recording session listener, a `<session_dir>/session.json` pointer and
    // `<session_dir>/bin/tddy-tools` wrapper, and an unrelated working directory containing no
    // `.tddy/session.json`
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
    let session_dir = tddy_home.path().join("sessions/01a2-wrapper");
    std::fs::create_dir_all(&session_dir).expect("session dir");
    let pointer_path = session_dir.join(SESSION_POINTER_FILENAME);
    let owner = SessionPointerOwner::this_process();
    std::fs::write(
        &pointer_path,
        json!({
            "socket": socket.to_string_lossy(),
            "repo_dir": tddy_home.path().to_string_lossy(),
            "owner": { "pid": owner.pid, "host": owner.host },
        })
        .to_string(),
    )
    .expect("write pointer");

    let bin_dir = session_dir.join(SESSION_TOOLS_BIN_SUBDIR);
    let real_tddy_tools = PathBuf::from(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    let _wrapper = write_session_tools_wrapper_on(
        &tddy_fs_testing::DiskFs,
        &bin_dir,
        &real_tddy_tools,
        &pointer_path,
    )
    .expect("write per-session tddy-tools wrapper");

    let unrelated_cwd = tempfile::tempdir().expect("unrelated cwd");
    let payload =
        r##"{"goal":"plan","prd":"# PRD\n\n## Summary\nFrom wrapper","todo":"- [ ] Step 1"}"##;
    let base_path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
    let mut env_pairs = vec![("PATH".to_string(), base_path)];
    prepend_path_entry(&mut env_pairs, &bin_dir);
    let updated_path = env_pairs
        .into_iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v)
        .expect("PATH entry");

    // When — an agent shell with zero `TDDY_*` env vars runs bare `tddy-tools submit` from an
    // unrelated working directory
    let output = tokio::task::spawn_blocking({
        let cwd = unrelated_cwd.path().to_path_buf();
        move || {
            let mut cmd = std::process::Command::new("/bin/sh");
            for (name, _) in std::env::vars() {
                if name.starts_with("TDDY_") {
                    cmd.env_remove(name);
                }
            }
            cmd.current_dir(&cwd)
                .env("PATH", updated_path)
                .args([
                    "-c",
                    "tddy-tools submit --goal plan --data \"$1\"",
                    "--",
                    payload,
                ])
                .output()
                .expect("run wrapper via sh")
        }
    })
    .await
    .expect("shell command completed");
    server.abort();

    // Then — the submit reached the listener and no `.tddy/session.json` was created in `cwd`
    let received = session.received.lock().expect("received").clone();
    assert_eq!(
        (output.status.code(), received),
        (Some(0), vec![Value::String("plan".to_string())]),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !unrelated_cwd.path().join(".tddy/session.json").exists(),
        "working directory must stay free of .tddy/session.json"
    );
}

#[test]
fn tddy_tools_ignores_a_session_pointer_planted_in_the_working_directory_or_parent_repo() {
    // Given — a parent repo carrying a dead-owner `.tddy/session.json` and a nested directory
    // beneath it
    let repo = tempfile::tempdir().expect("parent repo");
    let gone = an_exited_process_on_this_host();
    std::fs::create_dir_all(repo.path().join(".tddy")).expect(".tddy");
    std::fs::write(
        repo.path().join(".tddy/session.json"),
        json!({
            "socket": "/run/tddy/dead-parent.sock",
            "repo_dir": repo.path().to_string_lossy(),
            "owner": { "pid": gone.pid, "host": gone.host },
        })
        .to_string(),
    )
    .expect("write dead pointer");
    let nested = repo.path().join("packages/sub");
    std::fs::create_dir_all(&nested).expect("nested dir");

    // When — running `tddy-tools list-schemas` directly in the repo root and in the nested dir
    // with no `--session-file` and no `TDDY_*` env vars
    let run_in = |cwd: &std::path::Path| {
        let mut cmd = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
            "CARGO_BIN_EXE_tddy-tools"
        )));
        for (name, _) in std::env::vars() {
            if name.starts_with("TDDY_") {
                cmd.env_remove(name);
            }
        }
        cmd.current_dir(cwd)
            .arg("list-schemas")
            .output()
            .expect("run tddy-tools list-schemas")
    };
    let at_root = run_in(repo.path());
    let at_nested = run_in(&nested);

    // Then — both succeed because `tddy-tools` never consults `.tddy/session.json` in cwd or parents
    assert_eq!(
        at_root.status.code(),
        Some(0),
        "must ignore .tddy/session.json in cwd; stderr={}",
        String::from_utf8_lossy(&at_root.stderr)
    );
    assert_eq!(
        at_nested.status.code(),
        Some(0),
        "must ignore .tddy/session.json in parent repo; stderr={}",
        String::from_utf8_lossy(&at_nested.stderr)
    );
}
