//! Relayed stdio semantics on a live `tddy-supervisor`: optional `stderr_socket` separation,
//! caller stdin half-close (`SHUT_WR`) survival, and caller-ownership enforcement on `stderr_socket`.

mod support;

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::Duration;

use support::{a_service, a_supervisor, current_username, DenialAssertions};
#[cfg(target_os = "linux")]
use tddy_supervisor_api::api::request::SessionState;
use tddy_supervisor_api::api::request::SpawnRelayedRequest;
use tokio::net::UnixListener;

#[cfg(target_os = "linux")]
const RELAY_DEADLINE: Duration = Duration::from_secs(5);

fn a_listening_socket(name: &str) -> (tempfile::TempDir, PathBuf, UnixListener) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join(name);
    let listener = UnixListener::bind(&path).expect("bind socket");
    (dir, path, listener)
}

fn a_shell_relayed_spawn(
    script: &str,
    relay_socket: &Path,
    stderr_socket: Option<&Path>,
) -> SpawnRelayedRequest {
    SpawnRelayedRequest {
        os_user: current_username(),
        tool_path: PathBuf::from("/bin/sh"),
        args: vec!["-c".to_string(), script.to_string()],
        env: Default::default(),
        working_dir: None,
        relay_socket: relay_socket.to_path_buf(),
        stderr_socket: stderr_socket.map(Path::to_path_buf),
        scope: None,
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_relayed_child_completes_after_caller_stdin_half_close_and_streams_stdout_and_stderr_separately(
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Given a live supervisor allowing `/bin/sh`, and caller-owned stdout/stdin and stderr sockets
    let supervisor = a_supervisor()
        .managing(a_service("tddy-daemon").that_stays_alive())
        .allowing_the_current_user()
        .with_exec_root(Path::new("/bin/sh"))
        .start()
        .await;
    let client = supervisor.client().await;
    let (_relay_dir, relay_socket, relay_listener) = a_listening_socket("relay.sock");
    let (_stderr_dir, stderr_socket, stderr_listener) = a_listening_socket("stderr.sock");

    // When the caller spawns a command that reads stdin to EOF before writing stdout and stderr,
    // writes a line, and half-closes stdin (`SHUT_WR`)
    let script = r#"input=$(cat); printf 'out:%s\n' "$input"; printf 'err:%s\n' "$input" >&2"#;
    let spawned = client
        .spawn_relayed(a_shell_relayed_spawn(
            script,
            &relay_socket,
            Some(&stderr_socket),
        ))
        .await
        .expect("spawn relayed");
    let (relay_stream, _) = tokio::time::timeout(RELAY_DEADLINE, relay_listener.accept())
        .await
        .expect("supervisor connects to relay_socket")
        .expect("accept relay_socket");
    let (mut stderr_stream, _) = tokio::time::timeout(RELAY_DEADLINE, stderr_listener.accept())
        .await
        .expect("supervisor connects to stderr_socket")
        .expect("accept stderr_socket");

    let (mut stdout_reader, mut stdin_writer) = relay_stream.into_split();
    stdin_writer
        .write_all(b"passphrase-line")
        .await
        .expect("write stdin");
    stdin_writer
        .shutdown()
        .await
        .expect("half-close stdin write side");

    let mut stdout_bytes = Vec::new();
    let mut stderr_bytes = Vec::new();
    let (stdout_res, stderr_res) = tokio::time::timeout(RELAY_DEADLINE, async {
        tokio::join!(
            stdout_reader.read_to_end(&mut stdout_bytes),
            stderr_stream.read_to_end(&mut stderr_bytes),
        )
    })
    .await
    .expect("stdout and stderr finish within deadline");
    stdout_res.expect("read stdout");
    stderr_res.expect("read stderr");

    // Then both streams carry their exact bytes and the child exited 0 (not killed on SHUT_WR)
    assert_eq!(
        String::from_utf8_lossy(&stdout_bytes),
        "out:passphrase-line\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&stderr_bytes),
        "err:passphrase-line\n"
    );
    let status = supervisor.await_session_exit(&client, spawned.pid).await;
    assert_eq!(status.state, SessionState::Exited);
    assert_eq!(status.exit_code, Some(0));
}

#[tokio::test]
async fn a_relayed_spawn_with_a_symlink_stderr_socket_is_denied_without_spawning() {
    // Given a supervisor allowing `/bin/sh`, a valid relay socket, and a symlink stderr_socket
    let supervisor = a_supervisor()
        .managing(a_service("tddy-daemon").that_stays_alive())
        .allowing_the_current_user()
        .with_exec_root(Path::new("/bin/sh"))
        .start()
        .await;
    let (_relay_dir, relay_socket, _relay_listener) = a_listening_socket("relay.sock");
    let (stderr_dir, stderr_target, _stderr_listener) = a_listening_socket("stderr.sock");
    let stderr_symlink = stderr_dir.path().join("stderr-link.sock");
    std::os::unix::fs::symlink(&stderr_target, &stderr_symlink).expect("create symlink");

    // When the caller asks to relay stderr over the symlink
    let result = supervisor
        .client()
        .await
        .spawn_relayed(a_shell_relayed_spawn(
            "exit 0",
            &relay_socket,
            Some(&stderr_symlink),
        ))
        .await;

    // Then the supervisor refuses without disclosing why
    result.assert_denied_without_disclosure();
}
