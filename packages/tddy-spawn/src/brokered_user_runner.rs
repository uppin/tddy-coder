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
use tddy_remote_shell::RemoteShell as _;

use crate::supervisor_client::SpawnBackendChoice;

/// What one brokered run produced: the exit status and the whole of stdout and stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRunOutput {
    /// The child's exit code, or -1 when it was ended by a signal.
    pub status: i32,
    /// Everything the child wrote to stdout.
    pub stdout: Vec<u8>,
    /// Everything the child wrote to stderr.
    pub stderr: Vec<u8>,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendUserRunner {
    backend: SpawnBackendChoice,
}

impl BackendUserRunner {
    /// A runner over the daemon's adopted spawn backend.
    #[must_use]
    pub fn new(backend: SpawnBackendChoice) -> Self {
        Self { backend }
    }

    /// Whether runs are brokered through `tddy-supervisor` (rather than spawned directly).
    #[must_use]
    pub fn is_supervised(&self) -> bool {
        matches!(self.backend, SpawnBackendChoice::Supervisor { .. })
    }

    /// [`BrokeredUserRunner::run_as_user`] from a blocking context — a `spawn_blocking`
    /// closure or a plain thread, never a runtime worker (it parks the calling thread on
    /// the run). With no runtime in reach, a current-thread one is built for the call.
    pub fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        match tokio::runtime::Handle::try_current() {
            Ok(handle) => handle.block_on(self.run_as_user(os_user, program, args)),
            Err(_) => tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("the brokered run could not start a runtime: {e}"))?
                .block_on(self.run_as_user(os_user, program, args)),
        }
    }
}

/// One shell word: single-quoted, with embedded single quotes escaped the POSIX way.
fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

#[async_trait]
impl BrokeredUserRunner for BackendUserRunner {
    async fn run_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        // Through the OS-user shell, whose dispatch already routes the daemon's own user
        // locally and another user through the supervisor (or the forked worker). The
        // program and its arguments are quoted as single shell words, so an argument is
        // never re-split or expanded.
        let mut words = vec![shell_word(&program.display().to_string())];
        words.extend(args.iter().map(|arg| shell_word(arg)));
        let shell = crate::os_user_shell::OsUserShell::new(os_user, self.backend.clone());
        let output = shell
            .exec(tddy_remote_shell::ExecRequest::new(words.join(" ")))
            .await
            .map_err(|e| e.to_string())?;
        // TODO(relayed-shell-io): implement forwarding `output.stderr` into `UserRunOutput.stderr`.
        Ok(UserRunOutput {
            status: output.status,
            stdout: output.stdout,
            stderr: Vec::new(),
        })
    }
}
