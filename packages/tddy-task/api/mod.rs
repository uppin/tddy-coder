//! The values of a background task that outlive the registry that runs it: its lifecycle
//! status, and how a held child process ended.
//!
//! A crate that only reports or waits on a task — a spawn backend reporting its child's exit, a
//! session action reading a task's terminal status — depends on this interface rather than on
//! the registry that spawns, tracks and cancels tasks. The registry itself
//! ([`TaskRegistry`](crate::TaskRegistry) in `tddy-task`) keeps state and stays in the
//! implementation.

//! The pair lives in this interface, rather than in `tddy-spawn`: the terminal registry
//! (`tddy-cli-sessions`) holds the receiver, and it must not depend on the spawn backends.

use tokio::sync::oneshot;

/// Lifecycle status of a task.
///
/// Transitions: `Pending → Running` → one of `Completed | Failed | Cancelled`.
/// A cancel request while `Running` does not flip the status immediately; the body
/// handles its own cleanup, then reports the terminal state.
#[derive(Debug, Clone, PartialEq)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed { exit_code: Option<i32> },
    Failed { message: String },
    Cancelled,
}

impl TaskStatus {
    /// Returns true for any terminal status.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Completed { .. } | TaskStatus::Failed { .. } | TaskStatus::Cancelled
        )
    }
}

/// How a child process ended, as reported by whoever holds it.
///
/// The daemon is not always the parent of the processes its sessions run: a tool session's
/// `tddy-coder` is held by the forked spawn worker, by `tddy-supervisor`, or by a direct spawn's
/// wait thread. Each holder reports the child's end **once**, through an [`ExitSender`]; the
/// daemon side keeps the matching [`ExitReceiver`] — what a process tab of the session waits on
/// (`#session-liveness` 3/4).
///
/// How a held child ended. Exactly one of the two is set for a child the holder reaped: its exit
/// code, or the signal that killed it. A holder that knows only that the child is gone (the
/// supervisor reports no signal number) sets neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildExit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl ChildExit {
    /// The child exited with `code`.
    pub fn with_code(code: i32) -> Self {
        Self {
            code: Some(code),
            signal: None,
        }
    }

    /// The child was killed by `signal`.
    pub fn by_signal(signal: i32) -> Self {
        Self {
            code: None,
            signal: Some(signal),
        }
    }
}

/// The holder dropped its [`ExitSender`] without reporting an exit — it went away (a dead spawn
/// worker, a lost supervisor connection), and with it the daemon's only knowledge of the child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolderGone;

impl std::fmt::Display for HolderGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the child's holder went away without reporting its exit")
    }
}

impl std::error::Error for HolderGone {}

/// The holder's half: reports the child's end once, consuming itself.
#[derive(Debug)]
pub struct ExitSender(oneshot::Sender<ChildExit>);

impl ExitSender {
    /// Report the child's end. A receiver that is already gone has nobody left to tell, which is
    /// not the holder's failure.
    pub fn send(self, exit: ChildExit) {
        let _ = self.0.send(exit);
    }
}

/// The daemon's half: resolves exactly once, with the child's end or [`HolderGone`].
#[derive(Debug)]
pub struct ExitReceiver(oneshot::Receiver<ChildExit>);

impl ExitReceiver {
    /// Wait for the child's end.
    pub async fn exited(self) -> Result<ChildExit, HolderGone> {
        self.0.await.map_err(|_| HolderGone)
    }
}

/// A fresh pair for one spawned child.
pub fn exit_channel() -> (ExitSender, ExitReceiver) {
    let (tx, rx) = oneshot::channel();
    (ExitSender(tx), ExitReceiver(rx))
}
