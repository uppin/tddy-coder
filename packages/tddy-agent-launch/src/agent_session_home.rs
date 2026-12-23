//! Where a local session's **agent-facing** files live, and who writes them.
//!
//! A session has two kinds of per-session state. The daemon's own record (`.session.yaml`,
//! `changeset.yaml`, task logs) stays in the daemon's data directory, which only the daemon reads.
//! What the session's *agent* must read — its session pointer (`session.json`), the per-session
//! `bin/tddy-tools` wrapper, and the renewed `agent-session-token` — lives in the session's
//! **agent session home**:
//!
//! - [`AgentSessionHome::Daemon`] — the daemon's own session directory, written by this process.
//!   The agent runs as the daemon's own user: Tddy Desktop, a `--user` install, an unsupervised
//!   host. Nothing changes for these hosts.
//! - [`AgentSessionHome::User`] — `<user home>/.tddy/sessions/<session id>/`, the same layout an
//!   ssh target's session home has (`slot_files_over_shell`). Created and written **as the session's
//!   OS user** through that user's shell (`OsUserShell`, relayed by `tddy-supervisor`), so every
//!   file is the user's own and owner-only. Nothing is written by the daemon and `chown`ed after.
//!
//! See `docs/dev/1-WIP/2026-12-23-session-files-in-users-home.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_remote_shell::RemoteShell;
use tddy_rpc::Status;

/// The directory under a user's home that holds their agent session homes: `.tddy/sessions`.
pub const USER_SESSION_HOMES_SUBDIR: &str = ".tddy/sessions";

/// The agent session home of a session whose agent runs as another OS user than this daemon's:
/// `<user home>/.tddy/sessions/<session id>/`, reached through that user's shell.
#[derive(Clone)]
pub struct UserSessionHome {
    shell: Arc<dyn RemoteShell>,
    dir: PathBuf,
}

impl UserSessionHome {
    /// The session home of `session_id` for the user whose home directory is `user_home`, written
    /// through `shell` (that user's shell on this host).
    #[must_use]
    pub fn new(shell: Arc<dyn RemoteShell>, user_home: &Path, session_id: &str) -> Self {
        Self {
            shell,
            dir: user_home.join(USER_SESSION_HOMES_SUBDIR).join(session_id),
        }
    }

    /// `<user home>/.tddy/sessions/<session id>`.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The user's shell every write goes through.
    #[must_use]
    pub fn shell(&self) -> &Arc<dyn RemoteShell> {
        &self.shell
    }

    /// Write `bytes` to `<dir>/<name>` owner-only (`0600`), creating the directory (`0700`) first,
    /// all as the user. Returns the file's path.
    pub async fn write_owner_only(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, Status> {
        let _ = (name, bytes);
        todo!("session-files-in-users-home green step 1: write owner-only as the user")
    }

    /// Write `bytes` to `<dir>/<relative>` as an executable the user may run (`0755`), creating
    /// its directory first, as the user. Returns the file's path.
    pub async fn write_executable(&self, relative: &str, bytes: &[u8]) -> Result<PathBuf, Status> {
        let _ = (relative, bytes);
        todo!("session-files-in-users-home green step 1: write an executable as the user")
    }

    /// The contents of `<dir>/<name>`, read as the user; `None` when there is no such file.
    pub async fn read(&self, name: &str) -> Result<Option<Vec<u8>>, Status> {
        let _ = name;
        todo!("session-files-in-users-home green step 1: read as the user")
    }

    /// Remove the whole session home, as the user. A home that does not exist is not an error.
    pub async fn remove_all(&self) -> Result<(), Status> {
        todo!("session-files-in-users-home green step 1: remove the session home as the user")
    }
}

/// Where a local session's agent-facing files live.
#[derive(Clone)]
pub enum AgentSessionHome {
    /// The daemon's own session directory: the agent runs as this daemon's user.
    Daemon(PathBuf),
    /// The session user's own tddy home: the agent runs as another OS user.
    User(UserSessionHome),
}

impl AgentSessionHome {
    /// The directory the agent-facing files are in, as the agent sees it.
    #[must_use]
    pub fn dir(&self) -> &Path {
        match self {
            Self::Daemon(dir) => dir,
            Self::User(home) => home.dir(),
        }
    }
}

/// The agent session home of `session_id`, whose agent runs as `os_user` and whose daemon record
/// is `daemon_session_dir`: the user's own `~/.tddy/sessions/<id>` when this host is supervised
/// and `os_user` is not this daemon's own user, else `daemon_session_dir` exactly as today.
///
/// Refused when the host is supervised and `os_user` names no account with a home directory: the
/// agent's files are never put back in the daemon's directory instead.
pub fn agent_session_home_for(
    os_user: &str,
    session_id: &str,
    daemon_session_dir: &Path,
) -> Result<AgentSessionHome, Status> {
    let _ = (os_user, session_id, daemon_session_dir);
    todo!("session-files-in-users-home green step 2: resolve the agent session home")
}

#[cfg(test)]
mod agent_session_home_tests;
