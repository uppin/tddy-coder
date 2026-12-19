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

use std::path::Path;
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::time::Duration;

use crate::remote::GitRemoteSshEnv;

/// How long a remote `git` operation may run when `daemon.yaml` names no
/// `git.network_timeout_secs`: generous enough for a large repository over a slow link.
pub const DEFAULT_GIT_NETWORK_TIMEOUT: Duration = Duration::from_secs(300);

static GIT_NETWORK_TIMEOUT: OnceLock<Duration> = OnceLock::new();

/// Set the bound every remote `git` operation runs under. Called once at startup; later calls are
/// ignored, exactly like [`crate::set_git_ssh_command`].
pub fn set_git_network_timeout(timeout: Duration) {
    // TODO(git-runner): implement
    let _ = timeout;
    let _ = &GIT_NETWORK_TIMEOUT;
}

/// The bound remote `git` operations run under: what [`set_git_network_timeout`] set, else
/// [`DEFAULT_GIT_NETWORK_TIMEOUT`].
#[must_use]
pub fn git_network_timeout() -> Duration {
    // TODO(git-runner): implement
    unimplemented!("TODO(git-runner): git_network_timeout")
}

/// A `git` command for an operation that contacts a remote, in `repo_root`: closed stdin,
/// `GIT_TERMINAL_PROMPT=0`, and a batch-mode `GIT_SSH_COMMAND` — built from `daemon.yaml`'s
/// `git.ssh_command` when one is configured — whether or not `ssh_env` names a settled agent.
#[must_use]
pub fn remote_git_command(repo_root: &Path, ssh_env: &GitRemoteSshEnv) -> Command {
    crate::remote::git_remote_command(repo_root, ssh_env)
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
    command: Command,
    what: &str,
    within: Duration,
) -> Result<Output, String> {
    // TODO(git-runner): implement
    let _ = (command, what, within);
    unimplemented!("TODO(git-runner): run_bounded_remote_git_within")
}
