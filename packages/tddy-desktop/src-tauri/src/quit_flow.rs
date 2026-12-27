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

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tddy_session_activity::session_notification_publishing::resolve_session_label;
use tddy_session_lifecycle::connection_service::svc_shutdown_terminations::ShutdownTerminations;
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
        match (self.state, request) {
            (QuitState::Idle, QuitRequest::ExitRequested) => {
                self.state = QuitState::Stopping;
                QuitAction::HoldAndBegin
            }
            (QuitState::Stopping, QuitRequest::ExitRequested | QuitRequest::ForceQuit) => {
                QuitAction::CancelRemaining
            }
            (QuitState::Stopping, QuitRequest::TerminationsEnded) => {
                self.state = QuitState::Exiting;
                QuitAction::Exit
            }
            _ => QuitAction::LetThrough,
        }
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
    let terminations = host.begin_shutdown_terminations().await;
    on_progress(progress_of(host, &terminations));
    loop {
        if terminations.all_ended() {
            host.shut_down_the_rest().await;
            return QuitEnding::AllEnded;
        }
        tokio::select! {
            () = force.notified() => {
                // Each cancel SIGKILLs its agent at once (`#hard-stop` 1/5), so what remains
                // ends within milliseconds of this.
                for task in terminations.remaining() {
                    host.task_registry().cancel_task(&task.id).await;
                }
                while !terminations.all_ended() {
                    any_status_change(&terminations).await;
                }
                host.shut_down_the_rest().await;
                return QuitEnding::Forced;
            }
            () = any_status_change(&terminations) => {
                on_progress(progress_of(host, &terminations));
            }
        }
    }
}

/// Whether every termination in `terminations` has reached a terminal status.
trait AllEnded {
    fn all_ended(&self) -> bool;
}

impl AllEnded for ShutdownTerminations {
    fn all_ended(&self) -> bool {
        self.tasks().iter().all(|task| task.status().is_terminal())
    }
}

/// Resolve once any termination of `terminations` changes status — at once when none is left
/// running, so a caller re-checking after this never stalls.
async fn any_status_change(terminations: &ShutdownTerminations) {
    let woke = Arc::new(Notify::new());
    let mut waits = Vec::new();
    for task in terminations
        .tasks()
        .iter()
        .filter(|task| !task.status().is_terminal())
    {
        let mut watch = task.status_watch();
        let woke = Arc::clone(&woke);
        waits.push(tokio::spawn(async move {
            // Subscribed above: a task that ended in between reads terminal here, and the
            // wait ends at once instead of stalling for a change that already happened.
            if !watch.borrow_and_update().is_terminal() {
                let _ = watch.changed().await;
            }
            woke.notify_one();
        }));
    }
    if waits.is_empty() {
        return;
    }
    woke.notified().await;
    for wait in waits {
        wait.abort();
    }
}

/// The current progress report: every termination the quit started, and those still running.
fn progress_of(host: &DaemonSessionHost, terminations: &ShutdownTerminations) -> ShutdownProgress {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);
    let remaining = terminations
        .remaining()
        .iter()
        .map(|task| ShutdownTaskRow {
            session_id: task.session_id.clone(),
            label: resolve_session_label(
                &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
                Some(host.coding_agents().agents()),
                host.tddy_data_dir(),
                &task.session_id,
            ),
            task_id: task.id.0.clone(),
            step: task
                .log()
                .and_then(|log| log.tail(1).lines.into_iter().next_back())
                .map(|line| line.text)
                .unwrap_or_else(|| format!("{:?}", task.status())),
            elapsed_ms: now.saturating_sub(task.created_unix_ms),
        })
        .collect();
    ShutdownProgress {
        total: terminations.tasks().len(),
        remaining,
    }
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
