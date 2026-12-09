//! A daemon shutdown ends every agent that dies with it through a `terminate_session` task
//! (`#hard-stop` 3/5): its SIGTERM, its grace, a capture if it is still running, then SIGKILL — as on
//! any other stop — and waits for them all before anything else is stopped.
//!
//! Which agents: every held main that is **not** tmux-run, every process tab and every sandbox
//! runner. A tmux-run agent keeps running past the daemon, and the next start re-attaches it
//! (operator, 2026-12-09). Bash tabs are not agents, and are left to `kill_all`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-shutdown-tasks.md

use std::sync::Arc;
use std::time::Duration;

use tddy_task::TaskHandle;

use super::DaemonSessionHost;

/// How often a shutdown waiting on its terminations logs those still running.
pub const SHUTDOWN_PROGRESS_INTERVAL: Duration = Duration::from_secs(5);

/// What a session holds that a shutdown might end, as [`sessions_to_terminate_at_shutdown`] sees
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownCandidate {
    pub session_id: String,
    pub kind: ShutdownCandidateKind,
}

/// The kind of a [`ShutdownCandidate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownCandidateKind {
    /// A main the daemon's PTY runs: the agent itself, or a direct ssh/coder client.
    PtyMain,
    /// A main that is a tmux client attached to the agent's tmux session: the agent outlives the
    /// daemon.
    TmuxRunMain,
    /// A tool session's process tab.
    ProcessTab,
    /// A sandboxed session's runner.
    SandboxRunner,
}

/// The sessions a shutdown terminates, once each, in the order first seen: every candidate but a
/// tmux-run main.
#[must_use]
pub fn sessions_to_terminate_at_shutdown(candidates: &[ShutdownCandidate]) -> Vec<String> {
    // TODO(shutdown-tasks): implement
    let _ = candidates;
    todo!("sessions_to_terminate_at_shutdown")
}

/// The termination tasks a shutdown issued ([`DaemonSessionHost::begin_shutdown_terminations`]).
pub struct ShutdownTerminations {
    tasks: Vec<Arc<TaskHandle>>,
}

impl ShutdownTerminations {
    /// The terminations of `tasks`.
    #[must_use]
    pub fn of(tasks: Vec<Arc<TaskHandle>>) -> Self {
        Self { tasks }
    }

    /// Every task issued, in the order issued.
    #[must_use]
    pub fn tasks(&self) -> &[Arc<TaskHandle>] {
        &self.tasks
    }

    /// The tasks not yet at a terminal status.
    #[must_use]
    pub fn remaining(&self) -> Vec<Arc<TaskHandle>> {
        // TODO(shutdown-tasks): implement
        todo!("ShutdownTerminations::remaining")
    }

    /// Wait until every task has ended, logging `shutdown: N termination task(s) still running:
    /// <session ids>` every [`SHUTDOWN_PROGRESS_INTERVAL`] while any is running.
    pub async fn wait_all(&self) {
        // TODO(shutdown-tasks): implement
        todo!("ShutdownTerminations::wait_all")
    }
}

impl DaemonSessionHost {
    /// Issue a `terminate_session` task, `stop_cause = shutdown`, for every session
    /// [`sessions_to_terminate_at_shutdown`] picks from what this host holds, and return them
    /// without waiting. Each uses the configured grace and capture budget.
    pub async fn begin_shutdown_terminations(&self) -> ShutdownTerminations {
        // TODO(shutdown-tasks): implement — the held mains (tmux-run told apart), the process
        // tabs and the sandbox runners as candidates; StopTarget::resolve + spawn_termination with
        // StopCause::Shutdown for each picked session.
        todo!("begin_shutdown_terminations")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(session_id: &str, kind: ShutdownCandidateKind) -> ShutdownCandidate {
        ShutdownCandidate {
            session_id: session_id.to_string(),
            kind,
        }
    }

    #[test]
    fn a_tmux_run_main_is_never_issued_a_shutdown_termination() {
        // Given a PTY main, a tmux-run main, a process tab, and a sandbox runner of a session whose
        // PTY main is already a candidate
        let candidates = [
            a("pty", ShutdownCandidateKind::PtyMain),
            a("tmux", ShutdownCandidateKind::TmuxRunMain),
            a("tool", ShutdownCandidateKind::ProcessTab),
            a("pty", ShutdownCandidateKind::SandboxRunner),
            a("jailed", ShutdownCandidateKind::SandboxRunner),
        ];

        // Then every session but the tmux-run one is terminated, each once
        assert_eq!(
            sessions_to_terminate_at_shutdown(&candidates),
            ["pty", "tool", "jailed"]
        );
    }
}
