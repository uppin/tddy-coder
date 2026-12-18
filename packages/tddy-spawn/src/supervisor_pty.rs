//! Supervisor-brokered PTY spawning (`#supervised-rpi5 5/5`): wraps arbitrary user-space argv
//! under `/bin/sh -c 'exec "$@"' sh <argv...>` (permitted by root's `exec_roots`), calls
//! `SupervisorClient::spawn_pty`, and receives the PTY master descriptor via `SCM_RIGHTS`.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

/// Wrap `argv` as `["-c", "exec \"$@\"", "sh", argv[0], argv[1], ...]` for `/bin/sh`, preserving
/// every argument verbatim (including spaces, quotes, and metacharacters) while keeping
/// `tool_path = "/bin/sh"` under `tddy-supervisor`'s `exec_roots`.
#[must_use]
pub fn wrap_argv_for_sh_exec(argv: &[String]) -> Vec<String> {
    // TODO(supervised-pty-spawn): implement returning `["-c", "exec \"$@\"", "sh", ...argv]`.
    let _ = argv;
    Vec::new()
}

/// A live PTY process spawned through `tddy-supervisor::SpawnPty`.
pub struct SupervisedPtySpawn {
    pub pid: u32,
    pub master_fd: OwnedFd,
    pub supervisor_socket: PathBuf,
}

/// Request `tddy-supervisor` at `supervisor_socket` to spawn `argv` in a fresh PTY as `os_user`,
/// receiving the PTY master descriptor back over a private caller-owned Unix socket via `SCM_RIGHTS`.
#[allow(clippy::too_many_arguments)]
pub async fn spawn_pty_via_supervisor(
    supervisor_socket: &Path,
    os_user: &str,
    argv: &[String],
    env: BTreeMap<String, String>,
    working_dir: Option<PathBuf>,
    rows: u16,
    cols: u16,
) -> anyhow::Result<SupervisedPtySpawn> {
    // TODO(supervised-pty-spawn): implement binding a private caller-owned socket, calling
    // `SupervisorClient::spawn_pty` with `/bin/sh` + `wrap_argv_for_sh_exec(argv)`, accepting the
    // supervisor's connection, and reading the master `OwnedFd` via `recv_fd_over_socket`.
    let _ = (
        supervisor_socket,
        os_user,
        argv,
        env,
        working_dir,
        rows,
        cols,
    );
    anyhow::bail!("spawn_pty_via_supervisor not implemented")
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
