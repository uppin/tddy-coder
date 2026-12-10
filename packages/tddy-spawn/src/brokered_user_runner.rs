//! Running one program as an OS user and capturing its output, brokered when supervised
//! (`#supervised-host` 7/7).
//!
//! The daemon's probes — host tooling, private-key listing, `gh`, tmux — run programs as the
//! OS user they describe. In-process `spawn_as_user` cannot do that for another user unless
//! this process is root, which the supervised daemon is not. This port is the one seam those
//! call sites route through: under `tddy-supervisor` the run is brokered over its relayed
//! spawn; otherwise it is the direct spawn they use today. The backend is chosen once, from
//! how the daemon was started — never per call, and never as a fallback.

use std::path::Path;

use async_trait::async_trait;

use crate::supervisor_client::SpawnBackendChoice;

/// What one brokered run produced: the exit status and the whole of stdout. A relayed run's
/// stderr is logged by the supervisor, as the relayed shell's already is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRunOutput {
    /// The child's exit code, or -1 when it was ended by a signal.
    pub status: i32,
    /// Everything the child wrote to stdout.
    pub stdout: Vec<u8>,
}

/// Runs one program as one OS user and captures its output.
#[async_trait]
pub trait BrokeredUserRunner: Send + Sync {
    /// Run `program args...` as `os_user`. A run that cannot happen — an unreachable or
    /// refusing supervisor, a user this process may not become — is an `Err` naming the
    /// cause, never a run as this process's own user instead.
    async fn run_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String>;
}

/// The production runner: brokered under a supervisor, direct otherwise.
#[derive(Debug, Clone)]
pub struct BackendUserRunner {
    backend: SpawnBackendChoice,
}

impl BackendUserRunner {
    /// A runner over the daemon's adopted spawn backend.
    #[must_use]
    pub fn new(backend: SpawnBackendChoice) -> Self {
        Self { backend }
    }
}

#[async_trait]
impl BrokeredUserRunner for BackendUserRunner {
    async fn run_as_user(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<UserRunOutput, String> {
        // TODO(n7): implement — brokered over the supervisor's relayed spawn when
        // `self.backend` is `Supervisor`, the direct `spawn_as_user` otherwise, with the
        // same-user verdict of `OsUserShell` for the daemon's own user.
        Err(format!(
            "the brokered user runner is not implemented yet (backend: {:?})",
            self.backend
        ))
    }
}
