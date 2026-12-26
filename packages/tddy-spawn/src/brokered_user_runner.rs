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
#[derive(Debug, Clone)]
pub struct BackendUserRunner {
    backend: SpawnBackendChoice,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl BackendUserRunner {
    /// A runner over the daemon's adopted spawn backend.
    #[must_use]
    pub fn new(backend: SpawnBackendChoice, fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { backend, fs }
    }

    /// Whether runs are brokered through `tddy-supervisor` (rather than spawned directly).
    #[must_use]
    pub fn is_supervised(&self) -> bool {
        matches!(self.backend, SpawnBackendChoice::Supervisor { .. })
    }

    /// [`BrokeredUserRunner::run_as_user`] from synchronous code, wherever that code is called
    /// from — see [`block_on_run`]. It parks the calling thread on the run.
    pub fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        block_on_run(self.run_as_user(os_user, program, args))
    }
}

/// Drive `run` to its end from synchronous code, and park the calling thread until it ends.
///
/// The probes that broker a run are synchronous, but their callers are not all on a blocking
/// thread: a key gate resolves an OS user's agent socket straight from an RPC handler. Blocking a
/// runtime's own thread with `Handle::block_on` panics ("Cannot start a runtime from within a
/// runtime") and takes the handler down with it — so where the caller stands decides how:
/// - **A multi-thread runtime's worker, or a `spawn_blocking` thread:** `block_in_place` hands the
///   worker's other tasks to another worker first (a blocking thread has none), then the run is
///   driven on this runtime.
/// - **A current-thread runtime:** its one thread is the one being parked, so it cannot drive the
///   run; the run gets a runtime of its own on a scoped thread.
/// - **No runtime at all (a plain thread):** a current-thread runtime is built for the call.
pub fn block_on_run<T: Send>(
    run: impl std::future::Future<Output = Result<T, String>> + Send,
) -> Result<T, String> {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(|| handle.block_on(run))
        }
        Ok(_) => std::thread::scope(|scope| {
            scope
                .spawn(|| block_on_own_runtime(run))
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        }),
        Err(_) => block_on_own_runtime(run),
    }
}

/// `run` on a current-thread runtime built for it, on the calling thread.
fn block_on_own_runtime<T>(
    run: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("the brokered run could not start a runtime: {e}"))?
        .block_on(run)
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
        let shell = crate::os_user_shell::OsUserShell::new(
            os_user,
            self.backend.clone(),
            std::sync::Arc::clone(&self.fs),
        );
        let output = shell
            .exec(tddy_remote_shell::ExecRequest::new(words.join(" ")))
            .await
            .map_err(|e| e.to_string())?;
        Ok(UserRunOutput {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run that yields once before answering, so it needs a runtime to drive it.
    async fn an_asynchronous_run() -> Result<&'static str, String> {
        tokio::task::yield_now().await;
        Ok("answered")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_run_driven_from_a_spawn_blocking_thread_answers() {
        // Given a caller on a multi-thread runtime's blocking thread
        // When the run is driven from there
        let answered = tokio::task::spawn_blocking(|| block_on_run(an_asynchronous_run()))
            .await
            .expect("the blocking task ends without panicking");

        // Then it answers
        assert_eq!(answered, Ok("answered"));
    }

    #[test]
    fn a_run_driven_from_a_thread_with_no_runtime_answers() {
        // Given a caller with no runtime in reach
        // When the run is driven from there
        let answered = block_on_run(an_asynchronous_run());

        // Then a runtime is built for it, and it answers
        assert_eq!(answered, Ok("answered"));
    }
}
