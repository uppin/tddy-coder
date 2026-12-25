//! The one way a `git` operation that contacts a remote is run (`#deaf-peer` 1/5): bounded in
//! time, unable to prompt, and never on a terminal.
//!
//! 2026-12-19 a locked SSH key left three daemon workers inside `git fetch` for ten hours: ssh
//! opened `/dev/tty` to ask for a passphrase nobody would type, and nothing bounded the wait. Every
//! remote operation in this crate — and every crate that runs its own remote `git` — therefore
//! goes through [`run_bounded_remote_git`]:
//!
//! - ssh runs in batch mode on **every** path, settled agent or not ([`remote_git_command`]);
//! - the child starts in a session of its own, so it has **no controlling terminal** to open;
//! - stdin is closed and `GIT_TERMINAL_PROMPT=0`;
//! - a child still running at the bound is killed with its whole process group, and the error
//!   says so: `git fetch origin: no answer within 300 s — killed`.
//!
//! The bound is `daemon.yaml`'s `git.network_timeout_secs`, set once at startup through
//! [`set_git_network_timeout`]; unset, it is [`DEFAULT_GIT_NETWORK_TIMEOUT`].

use std::io::Read;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;
use tddy_git_exec_contract::GitProgram;

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::remote::GitRemoteSshEnv;

/// How long a remote `git` operation may run when `daemon.yaml` names no
/// `git.network_timeout_secs`: generous enough for a large repository over a slow link.
pub const DEFAULT_GIT_NETWORK_TIMEOUT: Duration = Duration::from_secs(300);

static GIT_NETWORK_TIMEOUT: OnceLock<Duration> = OnceLock::new();

/// Set the bound every remote `git` operation runs under. Called once at startup; later calls are
/// ignored, exactly like [`crate::set_git_ssh_command`].
pub fn set_git_network_timeout(timeout: Duration) {
    let _ = GIT_NETWORK_TIMEOUT.set(timeout);
}

/// The bound remote `git` operations run under: what [`set_git_network_timeout`] set, else
/// [`DEFAULT_GIT_NETWORK_TIMEOUT`].
#[must_use]
pub fn git_network_timeout() -> Duration {
    GIT_NETWORK_TIMEOUT
        .get()
        .copied()
        .unwrap_or(DEFAULT_GIT_NETWORK_TIMEOUT)
}

/// A `git` command for an operation that contacts a remote, in `repo_root`: closed stdin,
/// `GIT_TERMINAL_PROMPT=0`, and a batch-mode `GIT_SSH_COMMAND` — built from `daemon.yaml`'s
/// `git.ssh_command` when one is configured — whether or not `ssh_env` names a settled agent.
/// An error names `TDDY_GIT_BIN` when it points at no usable git.
pub fn remote_git_command(
    git: &GitProgram,
    repo_root: &Path,
    ssh_env: &GitRemoteSshEnv,
) -> Result<Command, String> {
    crate::remote::git_remote_command(git, repo_root, ssh_env)
}

/// Run `command` — built by [`remote_git_command`] — under [`git_network_timeout`]. `what` names
/// the operation in the error (`git fetch origin`).
pub fn run_bounded_remote_git(command: Command, what: &str) -> Result<Output, String> {
    run_bounded_remote_git_within(command, what, git_network_timeout())
}

/// [`run_bounded_remote_git`] with an explicit bound.
///
/// The child is started in a session of its own (no controlling terminal) and, when it is still
/// running at `within`, killed with its process group; the error is
/// `<what>: no answer within <N> s — killed`. A child that exits in time is returned as it exited,
/// success or not — the caller reads its status and stderr as before.
pub fn run_bounded_remote_git_within(
    mut command: Command,
    what: &str,
    within: Duration,
) -> Result<Output, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            // A session of its own, so neither git nor what it starts can open /dev/tty.
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(|e| format!("{what}: {e}"))?;
    let pid = child.id();
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_reader = thread::spawn(move || {
        let mut drained = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut drained);
        }
        drained
    });
    let stderr_reader = thread::spawn(move || {
        let mut drained = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut drained);
        }
        drained
    });
    let (finished, waited) = mpsc::channel();
    thread::spawn(move || {
        let _ = finished.send(child.wait());
    });
    match waited.recv_timeout(within) {
        Ok(Ok(status)) => {
            let stdout = stdout_reader.join().unwrap_or_default();
            let stderr = stderr_reader.join().unwrap_or_default();
            Ok(Output {
                status,
                stdout,
                stderr,
            })
        }
        Ok(Err(e)) => Err(format!("{what}: {e}")),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            #[cfg(unix)]
            unsafe {
                // The whole session, not just git: what it started must die with it.
                libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
            }
            #[cfg(not(unix))]
            let _ = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F", "/T"])
                .output();
            // Reap the child; the pipes close with the dead session, releasing the drains.
            let _ = waited.recv();
            let _ = stdout_reader.join();
            let _ = stderr_reader.join();
            Err(format!(
                "{what}: no answer within {} s — killed",
                within.as_secs()
            ))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err(format!("{what}: the git child ended without an answer"))
        }
    }
}
