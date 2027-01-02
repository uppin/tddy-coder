//! What a PTY opened by another process is adopted from.

use portable_pty::PtySize;
use std::future::Future;
use std::os::fd::OwnedFd;
use std::pin::Pin;
use tddy_task_handle::TaskStatus;

/// Everything [`PtySpawner::adopt_with_exit_hook`](crate::PtySpawner::adopt_with_exit_hook) needs
/// to register and pump an externally-spawned PTY process.
pub struct AdoptedPtySpec {
    pub session_id: String,
    pub terminal_id: String,
    pub kind: String,
    pub pid: u32,
    pub master_fd: OwnedFd,
    pub initial_size: PtySize,
    /// Resolves with the child's terminal [`TaskStatus`] once the child exits.
    pub exit_future: Pin<Box<dyn Future<Output = TaskStatus> + Send>>,
    /// Invoked when the task is cancelled (e.g. calls `SupervisorClient::stop_session(pid)`).
    pub stop_hook: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>,
}
