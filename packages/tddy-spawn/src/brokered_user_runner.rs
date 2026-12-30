//! Running one program as an OS user and capturing its output, brokered when supervised
//! (`#supervised-host` 7/7).
//!
//! The daemon's probes — host tooling, private-key listing, `gh`, tmux — run programs as the
//! OS user they describe. In-process `spawn_as_user` cannot do that for another user unless
//! this process is root, which the supervised daemon is not. [`BackendUserRunner`] is the one
//! seam those call sites route through, as the [`UserProcesses`] and [`UserShells`] ports of this
//! crate's interface: under `tddy-supervisor` the run is brokered over its relayed spawn;
//! otherwise it is the direct spawn they use today. The backend is chosen once, from how the
//! daemon was started — never per call, and never as a fallback.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_remote_shell::RemoteShell;

#[cfg(unix)]
use crate::api::user_processes::{CaptureAsUser, SpawnedAsUser, UserRunRefused};
use crate::api::user_processes::{UserProcesses, UserRunOutput};
use crate::api::user_shells::UserShells;
use crate::supervisor_client::SpawnBackendChoice;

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

    /// Run `program args...` as `os_user`. A run that cannot happen — an unreachable or
    /// refusing supervisor, a user this process may not become — is an `Err` naming the
    /// cause, never a run as this process's own user instead.
    pub async fn run_as_user(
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
        let output = self
            .os_user_shell(os_user)
            .exec(tddy_remote_shell::ExecRequest::new(words.join(" ")))
            .await
            .map_err(|e| e.to_string())?;
        Ok(UserRunOutput {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    /// [`Self::run_as_user`] from synchronous code, wherever that code is called from — see
    /// [`block_on_run`]. It parks the calling thread on the run.
    pub fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        block_on_run(self.run_as_user(os_user, program, args))
    }

    fn os_user_shell(&self, os_user: &str) -> crate::os_user_shell::OsUserShell {
        crate::os_user_shell::OsUserShell::new(os_user, self.backend.clone(), Arc::clone(&self.fs))
    }
}

impl UserProcesses for BackendUserRunner {
    fn is_supervised(&self) -> bool {
        BackendUserRunner::is_supervised(self)
    }

    fn run_blocking(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<UserRunOutput, String> {
        BackendUserRunner::run_blocking(self, os_user, program, args)
    }

    #[cfg(unix)]
    fn start_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<SpawnedAsUser, String> {
        crate::spawn_as_user::start_output_as_user(os_user, program, args)
            .map_err(|e| e.to_string())
    }

    #[cfg(unix)]
    fn run_output_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<CaptureAsUser, UserRunRefused> {
        crate::spawn_as_user::run_output_as_user(os_user, program, args).map_err(|e| {
            match e.downcast_ref::<tddy_daemon_kernel_privilege::CannotBecomeUser>() {
                Some(refusal) => UserRunRefused::CannotBecomeUser(refusal.to_string()),
                None => UserRunRefused::NotPrepared(e.to_string()),
            }
        })
    }

    #[cfg(unix)]
    fn run_capture_as_user(
        &self,
        os_user: &str,
        program: &Path,
        args: &[String],
    ) -> Result<String, String> {
        crate::spawn_as_user::run_capture_as_user(os_user, program, args).map_err(|e| e.to_string())
    }
}

impl UserShells for BackendUserRunner {
    fn is_supervised(&self) -> bool {
        BackendUserRunner::is_supervised(self)
    }

    fn shell_for(&self, os_user: &str, agent_socket: Option<PathBuf>) -> Arc<dyn RemoteShell> {
        let shell = self.os_user_shell(os_user);
        match agent_socket {
            Some(socket) => Arc::new(shell.with_agent_socket(socket)),
            None => Arc::new(shell),
        }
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
fn block_on_run<T: Send>(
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_run_driven_from_an_async_task_on_a_multi_thread_runtime_answers() {
        // Given a caller on a multi-thread runtime's worker — where the daemon's key gate
        // resolves an OS user's agent socket, inside an RPC handler
        // When the run is driven from that async task, without `spawn_blocking`
        let answered = block_on_run(an_asynchronous_run());

        // Then it answers instead of panicking the worker
        assert_eq!(answered, Ok("answered"));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_run_driven_from_a_current_thread_runtime_answers() {
        // Given a caller on a current-thread runtime's only thread
        // When the run is driven from that async task
        let answered = block_on_run(an_asynchronous_run());

        // Then it answers instead of panicking or parking the runtime on its own work
        assert_eq!(answered, Ok("answered"));
    }

    #[test]
    fn the_shell_opened_for_a_user_is_addressed_to_that_user() {
        // Given the runner of an unsupervised host
        let runner =
            BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs());

        // When a shell is opened for a user
        let shell = runner.shell_for("ada", None);

        // Then it is that user's shell
        assert_eq!(
            shell.address(),
            tddy_remote_shell::ShellAddress::new("os-user", "ada".to_string())
        );
    }
}
