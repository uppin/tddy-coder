//! Running a program of this host as one of its OS users.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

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

/// A child started by [`UserProcesses::start_output_as_user`] and still running, with its pipes
/// already detached.
#[cfg(unix)]
pub struct SpawnedAsUser {
    /// The path actually executed — what an error message should name. It is not the one the caller
    /// passed whenever a relative path was anchored.
    pub resolved_program: PathBuf,
    /// The live child, for the caller to own. Owning it is the whole point: it is the only handle
    /// that can end a command which overruns a deadline, and the only one that can `wait()` it
    /// afterwards so the spawn layer does not keep it as a zombie.
    pub child: std::process::Child,
    /// Detached here instead of being left on `child`, so a caller can hand the pipes to a reader
    /// thread while keeping the kill handle for itself. The two are not separable afterwards.
    pub stdout: std::process::ChildStdout,
    /// The child's stderr — kept apart from stdout because callers classify the two differently.
    pub stderr: std::process::ChildStderr,
}

/// Runs programs of this host as its OS users. A run that cannot happen is an `Err` naming the
/// cause, never a run as this process's own user instead.
pub trait UserProcesses: std::fmt::Debug + Send + Sync {
    /// Whether runs are brokered through `tddy-supervisor`, rather than started by this process.
    fn is_supervised(&self) -> bool;

    /// Run `program args...` as `os_user` to its end, and park the calling thread on it. It may be
    /// called from any thread, a runtime's own included.
    fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String>;

    /// Start `program args...` as `os_user` from this process, and hand back the running child.
    #[cfg(unix)]
    fn start_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<SpawnedAsUser, String>;

    /// Run it from this process and capture stdout. A non-zero exit is an `Err` carrying stderr.
    #[cfg(unix)]
    fn run_capture_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<String, String>;
}
