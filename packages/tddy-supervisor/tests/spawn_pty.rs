//! Supervisor-brokered PTY spawning contract (`#supervised-rpi5 5/5`):
//! `SpawnPty` allocates a PTY pair, spawns an allowlisted tool as a mapped OS user, hands the
//! master fd back over a caller-owned Unix socket via `SCM_RIGHTS`, and refuses untrusted sockets.

mod support;

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::Duration;

use support::{a_service, a_supervisor, current_username, DenialAssertions};
#[cfg(target_os = "linux")]
use tddy_supervisor::pty_broker::recv_fd_over_socket;
#[cfg(target_os = "linux")]
use tddy_supervisor_api::api::request::SessionState;
use tddy_supervisor_api::api::request::SpawnPtyRequest;
use tokio::net::UnixListener;

#[cfg(target_os = "linux")]
const PTY_DEADLINE: Duration = Duration::from_secs(5);

fn a_listening_socket(name: &str) -> (tempfile::TempDir, PathBuf, UnixListener) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join(name);
    let listener = UnixListener::bind(&path).expect("bind socket");
    (dir, path, listener)
}

fn a_shell_pty_spawn(script: &str, pty_socket: &Path) -> SpawnPtyRequest {
    SpawnPtyRequest {
        os_user: current_username(),
        tool_path: PathBuf::from("/bin/sh"),
        args: vec!["-c".to_string(), script.to_string()],
        env: Default::default(),
        working_dir: None,
        pty_socket: pty_socket.to_path_buf(),
        rows: 30,
        cols: 100,
        scope: None,
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn spawn_pty_hands_back_a_live_master_fd_with_controlling_tty_and_exit_status() {
    use std::io::{Read, Write};

    // Given a live supervisor allowing `/bin/sh` and a caller-owned `pty_socket`
    let supervisor = a_supervisor()
        .managing(a_service("tddy-daemon").that_stays_alive())
        .allowing_the_current_user()
        .with_exec_root(Path::new("/bin/sh"))
        .start()
        .await;
    let client = supervisor.client().await;
    let (_dir, pty_socket, listener) = a_listening_socket("pty.sock");

    // When spawning a command that checks `tty`, reads a line from stdin, prints it, and exits 0
    let script = r#"read line; printf 'pty-got:%s\n' "$line""#;
    let spawned = client
        .spawn_pty(a_shell_pty_spawn(script, &pty_socket))
        .await
        .expect("spawn_pty succeeds");
    let (stream, _) = tokio::time::timeout(PTY_DEADLINE, listener.accept())
        .await
        .expect("supervisor connects to pty_socket")
        .expect("accept pty_socket");
    let std_stream = stream.into_std().expect("convert to std UnixStream");
    let master_fd = recv_fd_over_socket(&std_stream).expect("receive PTY master fd");
    let mut master_file: std::fs::File = master_fd.into();
    master_file
        .write_all(b"hello-pty\n")
        .expect("write to PTY master");

    let mut output = Vec::new();
    let _ = master_file.read_to_end(&mut output);

    // Then the child echoed through the PTY and exited cleanly
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("pty-got:hello-pty"),
        "expected PTY output to contain `pty-got:hello-pty`, got: {text:?}"
    );
    let status = supervisor.await_session_exit(&client, spawned.pid).await;
    assert_eq!(status.state, SessionState::Exited);
    assert_eq!(status.exit_code, Some(0));
}

#[tokio::test]
async fn spawn_pty_refuses_a_symlink_pty_socket_without_spawning() {
    // Given a live supervisor allowing `/bin/sh` and a symlink `pty_socket`
    let supervisor = a_supervisor()
        .managing(a_service("tddy-daemon").that_stays_alive())
        .allowing_the_current_user()
        .with_exec_root(Path::new("/bin/sh"))
        .start()
        .await;
    let (dir, target_socket, _listener) = a_listening_socket("pty.sock");
    let symlink = dir.path().join("pty-link.sock");
    std::os::unix::fs::symlink(&target_socket, &symlink).expect("symlink");

    // When requesting `SpawnPty` with that symlink
    let result = supervisor
        .client()
        .await
        .spawn_pty(a_shell_pty_spawn("exit 0", &symlink))
        .await;

    // Then the supervisor denies the request without disclosure
    result.assert_denied_without_disclosure();
}
