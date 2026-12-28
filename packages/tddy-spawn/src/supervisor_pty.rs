//! Supervisor-brokered PTY spawning (`#supervised-rpi5 5/5`): wraps arbitrary user-space argv
//! under `/bin/sh -c 'exec "$@"'` (permitted by root's `exec_roots`), calls
//! `SupervisorClient::spawn_pty`, and receives the PTY master descriptor via `SCM_RIGHTS`.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tddy_supervisor::{SessionState, SpawnPtyRequest, SupervisorClient};

/// Wrap `argv` as `["-c", "exec \"$@\"", "sh", argv[0], argv[1], ...]` for `/bin/sh`, preserving
/// every argument verbatim (including spaces, quotes, and metacharacters) while keeping
/// `tool_path = "/bin/sh"` under `tddy-supervisor`'s `exec_roots`.
#[must_use]
pub fn wrap_argv_for_sh_exec(argv: &[String]) -> Vec<String> {
    let mut wrapped = Vec::with_capacity(argv.len() + 3);
    wrapped.push("-c".to_string());
    wrapped.push("exec \"$@\"".to_string());
    wrapped.push("sh".to_string());
    wrapped.extend(argv.iter().cloned());
    wrapped
}

/// A live PTY process spawned through `tddy-supervisor::SpawnPty`.
pub struct SupervisedPtySpawn {
    pub pid: u32,
    pub master_fd: OwnedFd,
    pub supervisor_socket: PathBuf,
}

/// Request `tddy-supervisor` at `supervisor_socket` to spawn `argv` in a fresh PTY as `os_user`,
/// receiving the PTY master descriptor back over a private caller-owned Unix socket via `SCM_RIGHTS`.
/// The terminal opens at `(rows, cols)`.
pub async fn spawn_pty_via_supervisor(
    fs: &dyn tddy_fs_contract::Fs,
    supervisor_socket: &Path,
    os_user: &str,
    argv: &[String],
    env: BTreeMap<String, String>,
    working_dir: Option<PathBuf>,
    (rows, cols): (u16, u16),
) -> anyhow::Result<SupervisedPtySpawn> {
    let pty_dir = std::env::temp_dir().join(format!(
        "tddy-pty-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    // The handover socket is the supervisor's only proof of who called: its directory is
    // created owner-only up front, through the filesystem port like all production disk I/O.
    fs.create_dir_all_with_mode(&pty_dir, 0o700)
        .map_err(|error| anyhow::anyhow!("create the PTY handover directory: {error}"))?;
    let pty_socket = pty_dir.join("pty.sock");
    let listener = tokio::net::UnixListener::bind(&pty_socket)
        .map_err(|error| anyhow::anyhow!("listen for the PTY handover: {error}"))?;
    let client = SupervisorClient::connect(supervisor_socket)
        .await
        .map_err(|error| anyhow::anyhow!("reach tddy-supervisor: {error}"))?;
    let spawned = client
        .spawn_pty(SpawnPtyRequest {
            os_user: os_user.to_string(),
            tool_path: PathBuf::from("/bin/sh"),
            args: wrap_argv_for_sh_exec(argv),
            env,
            working_dir,
            pty_socket: pty_socket.clone(),
            rows,
            cols,
            scope: None,
        })
        .await
        .map_err(|error| anyhow::anyhow!("spawn the supervised PTY: {error}"))?;
    let (stream, _) = listener
        .accept()
        .await
        .map_err(|error| anyhow::anyhow!("accept the PTY handover: {error}"))?;
    // The path has served its purpose: the handover rides the accepted connection, so the
    // socket and its directory are removed rather than left for the next spawn to trip over.
    drop(listener);
    let _ = fs.remove_file(&pty_socket);
    let _ = fs.remove_dir(&pty_dir);
    let std_stream = stream
        .into_std()
        .map_err(|error| anyhow::anyhow!("take the PTY handover socket: {error}"))?;
    let master_fd = tddy_supervisor::pty_broker::recv_fd_over_socket(&std_stream)
        .map_err(|error| anyhow::anyhow!("receive the PTY master: {error}"))?;
    Ok(SupervisedPtySpawn {
        pid: spawned.pid,
        master_fd,
        supervisor_socket: supervisor_socket.to_path_buf(),
    })
}

/// Wait until the supervisor reports `pid` exited, polling `SessionStatus`: the exit half of an
/// adopted supervised PTY, whose child the supervisor reaps.
pub async fn wait_for_supervised_pty_exit(
    supervisor_socket: &Path,
    pid: u32,
) -> tddy_task_api::api::TaskStatus {
    use tddy_task_api::api::TaskStatus;
    let client = match SupervisorClient::connect(supervisor_socket).await {
        Ok(client) => client,
        Err(error) => {
            return TaskStatus::Failed {
                message: format!("the supervisor could not be reached for PTY {pid}: {error}"),
            };
        }
    };
    loop {
        match client.session_status(pid).await {
            Ok(status) if status.state == SessionState::Exited => {
                return match status.exit_code {
                    Some(code) => TaskStatus::Completed {
                        exit_code: Some(code),
                    },
                    None => TaskStatus::Failed {
                        message: format!("supervised PTY {pid} ended by a signal"),
                    },
                };
            }
            Ok(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            Err(error) => {
                return TaskStatus::Failed {
                    message: format!("the supervisor lost PTY {pid}: {error}"),
                };
            }
        }
    }
}

/// Ask the supervisor to stop `pid`: the cancel half of an adopted supervised PTY.
pub async fn stop_supervised_pty(supervisor_socket: &Path, pid: u32) {
    if let Ok(client) = SupervisorClient::connect(supervisor_socket).await {
        let _ = client.stop_session(pid).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_argv_for_sh_exec_preserves_arguments_with_spaces_and_quotes() {
        // Given a CLI agent argv containing spaces, quotes, and shell metacharacters
        let argv = vec![
            "/home/mantas/.local/bin/claude".to_string(),
            "--prompt".to_string(),
            "hello 'world' $HOME".to_string(),
        ];

        // When wrapped for `/bin/sh`
        let wrapped = wrap_argv_for_sh_exec(&argv);

        // Then `sh -c 'exec "$@"' sh <argv...>` preserves every argument verbatim
        assert_eq!(
            wrapped,
            vec![
                "-c",
                "exec \"$@\"",
                "sh",
                "/home/mantas/.local/bin/claude",
                "--prompt",
                "hello 'world' $HOME",
            ]
        );
    }
}
