//! `tddy-tools submit` must complete against the real Unix relay without the presenter calling
//! `poll_tool_calls()`. Exercises the CLI + socket path; `tddy-core` has a lower-level regression
//! (`toolcall_relay_presenter_stuck`) using a raw stream.

use serde_json::json;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use tddy_core::toolcall::start_toolcall_listener;

#[test]
#[cfg(unix)]
fn submit_exits_ok_when_presenter_never_polls() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    // Given
    let tddy_data_dir =
        std::env::temp_dir().join(format!("tddy-submit-relay-{}", std::process::id()));
    std::fs::create_dir_all(&tddy_data_dir).unwrap();
    let (socket_path, _hold_tool_rx) = start_toolcall_listener(
        std::sync::Arc::new(tddy_fs::DiskFs),
        None,
        None,
        tddy_data_dir,
    )
    .expect("start listener");
    let sock = socket_path.clone();
    let bin = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )))
    .get_program()
    .to_owned();

    let data = json!({"goal": "plan", "prd": "# minimal"}).to_string();

    let (tx, rx) = mpsc::channel();

    // When
    thread::spawn(move || {
        let out = Command::new(bin)
            .env("TDDY_SOCKET", &sock)
            .args(["submit", "--goal", "plan", "--data", &data])
            .output();
        let _ = tx.send(out);
    });

    // No wall-clock budget: fork/exec and the relay round trip stretch under load, and any
    // short deadline reports a busy machine as a hung submit. Wait on the completion event
    // itself instead. A submit that fails fast still fails fast — the spawned thread sends
    // whatever `.output()` returns — and a thread that dies before sending disconnects the
    // channel, so `recv` returns `Err` rather than blocking. The Bazel test timeout is the
    // only backstop for a truly hung child, exactly like #1352's readiness waits.
    let child_result = rx
        .recv()
        .expect("submit thread died before reporting the child result");
    let child_out = child_result.expect("tddy-tools spawn");

    // Then
    assert!(
        child_out.status.success(),
        "tddy-tools should exit 0; stderr={}",
        String::from_utf8_lossy(&child_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&child_out.stdout);
    assert!(
        stdout.contains("\"status\":\"ok\""),
        "expected ok status in relay JSON on stdout; got: {stdout}"
    );
    assert!(
        stdout.contains("\"goal\":\"plan\""),
        "expected goal=plan in relay JSON on stdout; got: {stdout}"
    );
}
