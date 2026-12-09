//! Quitting Tddy Desktop with agents still running (`#hard-stop` 5/5).
//!
//! The first quit request is held (`prevent_exit`). The daemon's shutdown terminations (#hard-stop
//! 3/5) start on the async runtime, off the UI thread. Progress is emitted to the page — which shows
//! the shutdown dialog — on every task status change. The app exits by itself once every task has
//! ended. Force quit, or a second quit request, cancels every remaining task, and each cancel
//! SIGKILLs its agent at once (#hard-stop 1/5); then the app exits. A quit with nothing running
//! exits at once, with no dialog.
//!
//! [`QuitFlow`] is the pure decision of what each request does. [`drive_quit`] runs the
//! terminations against a host and reports how they ended. The Tauri glue (`lib.rs`'s run loop, the
//! `tddy_force_quit` command, the `tddy://shutdown-progress` event) only connects the two.
//!
//! PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md

use serde::Serialize;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tokio::sync::Notify;

/// The event the page's shutdown dialog listens on.
pub const SHUTDOWN_PROGRESS_EVENT: &str = "tddy://shutdown-progress";

/// The command the page's Force quit invokes.
pub const FORCE_QUIT_COMMAND: &str = "tddy_force_quit";

/// Where a quit stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitState {
    /// Nothing asked to quit yet.
    Idle,
    /// Held, while the shutdown terminations run.
    Stopping,
    /// Every termination ended, or was forced: the next exit request is let through.
    Exiting,
}

/// What reaches the quit flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitRequest {
    /// The OS or the user asked the app to quit: Cmd+Q, the last window closed, SIGTERM.
    ExitRequested,
    /// The dialog's Force quit.
    ForceQuit,
    /// Every shutdown termination has ended.
    TerminationsEnded,
}

/// What the run loop does about a [`QuitRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitAction {
    /// Hold the exit and start the shutdown terminations.
    HoldAndBegin,
    /// Cancel every remaining termination (each SIGKILLs its agent), keeping the exit held until
    /// they have ended.
    CancelRemaining,
    /// Finish the shutdown and exit.
    Exit,
    /// Let this exit request through.
    LetThrough,
}

/// The decision of what each quit request does.
#[derive(Debug)]
pub struct QuitFlow {
    state: QuitState,
}

impl Default for QuitFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl QuitFlow {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: QuitState::Idle,
        }
    }

    #[must_use]
    pub fn state(&self) -> QuitState {
        self.state
    }

    /// What `request` does now, moving the flow on.
    pub fn on(&mut self, request: QuitRequest) -> QuitAction {
        // TODO(quit-dialog): implement
        let _ = request;
        todo!("QuitFlow::on")
    }
}

/// One termination task still running, as the dialog lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShutdownTaskRow {
    pub session_id: String,
    /// The session's display label.
    pub label: String,
    pub task_id: String,
    /// The task's current step, its latest log line: "waiting for exit", "capturing", …
    pub step: String,
    pub elapsed_ms: u64,
}

/// The payload of [`SHUTDOWN_PROGRESS_EVENT`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShutdownProgress {
    /// Every termination the quit started.
    pub total: usize,
    pub remaining: Vec<ShutdownTaskRow>,
}

/// How a quit's terminations ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitEnding {
    /// Every task ended by itself.
    AllEnded,
    /// `force` was notified, and every remaining task was cancelled.
    Forced,
}

/// Start `host`'s shutdown terminations, report each change of what remains to `on_progress`
/// (the first report names every task), and wait for them all, or until `force` is notified,
/// which cancels the remaining ones. Then stop what remains of the daemon's children.
pub async fn drive_quit(
    host: &DaemonSessionHost,
    force: &Notify,
    on_progress: &(dyn Fn(ShutdownProgress) + Send + Sync),
) -> QuitEnding {
    // TODO(quit-dialog): implement
    let _ = (host, force, on_progress);
    todo!("drive_quit")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(requests: &[QuitRequest]) -> (QuitFlow, Vec<QuitAction>) {
        let mut flow = QuitFlow::new();
        let actions = requests.iter().map(|r| flow.on(*r)).collect();
        (flow, actions)
    }

    #[test]
    fn the_first_quit_request_is_held_while_the_terminations_begin() {
        let (flow, actions) = after(&[QuitRequest::ExitRequested]);
        assert_eq!(actions, [QuitAction::HoldAndBegin]);
        assert_eq!(flow.state(), QuitState::Stopping);
    }

    #[test]
    fn the_app_exits_once_every_termination_has_ended() {
        let (flow, actions) = after(&[QuitRequest::ExitRequested, QuitRequest::TerminationsEnded]);
        assert_eq!(actions, [QuitAction::HoldAndBegin, QuitAction::Exit]);
        assert_eq!(flow.state(), QuitState::Exiting);
    }

    #[test]
    fn force_quit_cancels_the_remaining_terminations() {
        let (_, actions) = after(&[QuitRequest::ExitRequested, QuitRequest::ForceQuit]);
        assert_eq!(
            actions,
            [QuitAction::HoldAndBegin, QuitAction::CancelRemaining]
        );
    }

    #[test]
    fn a_second_quit_request_forces_the_quit() {
        let (_, actions) = after(&[QuitRequest::ExitRequested, QuitRequest::ExitRequested]);
        assert_eq!(
            actions,
            [QuitAction::HoldAndBegin, QuitAction::CancelRemaining]
        );
    }

    #[test]
    fn the_exit_the_flow_itself_asks_for_is_let_through() {
        let (_, actions) = after(&[
            QuitRequest::ExitRequested,
            QuitRequest::TerminationsEnded,
            QuitRequest::ExitRequested,
        ]);
        assert_eq!(actions[2], QuitAction::LetThrough);
    }
}
