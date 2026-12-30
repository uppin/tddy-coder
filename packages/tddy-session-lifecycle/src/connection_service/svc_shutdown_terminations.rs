//! A daemon shutdown ends every agent that dies with it through a `terminate_session` task
//! (`#hard-stop` 3/5): its SIGTERM, its grace, a capture if it is still running, then SIGKILL — as on
//! any other stop — and waits for them all before anything else is stopped.
//!
//! Which agents: every held main that is **not** tmux-run, every process tab and every sandbox
//! runner. A tmux-run agent keeps running past the daemon, and the next start re-attaches it
//! (operator, 2026-12-09). Bash tabs are not agents, and are left to `kill_all`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-shutdown-tasks.md

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;

use tddy_agent_launch::stop_target::StopTarget;
use tddy_agent_launch::terminate_capture::{freeze_captures_dir, CaptureStep, OsCapturer};
use tddy_agent_launch::terminate_task::{spawn_termination, StopCause, TerminateAgent};
use tddy_core::session_lifecycle::unified_session_dir_path;

use tddy_task_api::api::TaskHandle;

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
    let mut picked = Vec::new();
    for candidate in candidates {
        if candidate.kind == ShutdownCandidateKind::TmuxRunMain {
            continue;
        }
        if !picked.contains(&candidate.session_id) {
            picked.push(candidate.session_id.clone());
        }
    }
    picked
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
        self.tasks
            .iter()
            .filter(|task| !task.status().is_terminal())
            .cloned()
            .collect()
    }

    /// Wait until every task has ended, logging `shutdown: N termination task(s) still running:
    /// <session ids>` every [`SHUTDOWN_PROGRESS_INTERVAL`] while any is running.
    pub async fn wait_all(&self) {
        loop {
            let running: Vec<&Arc<TaskHandle>> = self
                .tasks
                .iter()
                .filter(|task| !task.status().is_terminal())
                .collect();
            if running.is_empty() {
                return;
            }
            let ids: Vec<&str> = running
                .iter()
                .map(|task| task.session_id.as_str())
                .collect();
            log::info!(
                "shutdown: {} termination task(s) still running: {}",
                running.len(),
                ids.join(", ")
            );
            // Subscribed after the check above, so a task that ended in between reads terminal
            // here and the wait is skipped instead of stalling a full interval.
            let mut watches: Vec<_> = running.iter().map(|task| task.status_watch()).collect();
            if watches.iter().all(|watch| watch.borrow().is_terminal()) {
                continue;
            }
            // A status change ends the wait early; the interval elapsing re-logs the progress.
            let changes = join_all(watches.iter_mut().map(|watch| async {
                let _ = watch.changed().await;
            }));
            tokio::select! {
                _ = tokio::time::sleep(SHUTDOWN_PROGRESS_INTERVAL) => {}
                _ = changes => {}
            }
        }
    }
}

/// Whether the session in `session_dir` runs its agent in tmux — locally or on a target: its
/// record names a tmux session, as [`StopTarget::resolve`] reads it. Either way the agent
/// outlives the daemon, so a shutdown never terminates it.
fn session_runs_in_tmux(fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>, session_dir: &Path) -> bool {
    tddy_core::read_session_metadata_on(&**fs, session_dir)
        .map(|metadata| metadata.tmux_session.is_some())
        .unwrap_or(false)
}

impl DaemonSessionHost {
    /// Issue a `terminate_session` task, `stop_cause = shutdown`, for every session
    /// [`sessions_to_terminate_at_shutdown`] picks from what this host holds, and return them
    /// without waiting. Each uses the configured grace and capture budget.
    pub async fn begin_shutdown_terminations(&self) -> ShutdownTerminations {
        let picked = sessions_to_terminate_at_shutdown(&self.shutdown_candidates().await);
        // Resolve every picked session first; the spawns below then run concurrently, so all
        // graces run at once.
        let mut to_spawn = Vec::new();
        for session_id in &picked {
            let session_dir = unified_session_dir_path(&self.tddy_data_dir, session_id);
            match StopTarget::resolve(
                &*self.fs,
                &self.cli_manager,
                &self.sandbox_manager,
                // Only a local tmux run's pane needs its OS user, and tmux-run sessions are
                // never picked above — so no shutdown termination resolves through this.
                "",
                &session_dir,
                session_id,
            )
            .await
            {
                Ok(Some(target)) => {
                    // Before anything is signalled: the main's exit must read as stopped by the
                    // daemon, whatever exit status the signalled process answers with — the same
                    // mark a per-session stop makes.
                    self.cli_manager.mark_main_stopping(session_id).await;
                    to_spawn.push((session_id.clone(), session_dir, target));
                }
                Ok(None) => {
                    log::debug!(
                        "shutdown: {session_id} holds nothing to terminate; issuing no task"
                    );
                }
                Err(status) => {
                    log::debug!("shutdown: {session_id} does not resolve to a target: {status}");
                }
            }
        }
        let grace = self.config.session_stop.grace();
        let budget = self.config.session_stop.capture_budget();
        let registry = &*self.task_registry;
        let spawns = to_spawn
            .into_iter()
            .map(|(session_id, session_dir, target)| {
                let cli = Arc::clone(&self.cli_manager);
                let fs = std::sync::Arc::clone(&self.fs);
                async move {
                    spawn_termination(
                        registry,
                        &session_id,
                        StopCause::Shutdown,
                        TerminateAgent {
                            fs,
                            target,
                            grace,
                            cli,
                            session_id: session_id.clone(),
                            capture: Some(CaptureStep {
                                capturer: Arc::new(OsCapturer {
                                    processes: Arc::new(tddy_metrics::OsProcesses),
                                }),
                                into: freeze_captures_dir(&session_dir),
                                budget,
                                // This host publishes no session notifications: a stop without one
                                // still captures, and still names the directory in its answer.
                                announce: None,
                            }),
                        },
                    )
                    .await
                }
            });
        ShutdownTerminations::of(join_all(spawns).await)
    }

    /// Everything this host holds that a shutdown ends through a termination task: each held
    /// main that is not tmux-run, each process tab, and each sandbox session with a runner — in
    /// that order per session, so [`sessions_to_terminate_at_shutdown`] keeps the main's
    /// position when a session holds several.
    async fn shutdown_candidates(&self) -> Vec<ShutdownCandidate> {
        let live = self.cli_manager.live_agent_sessions().await;
        let mut ids: Vec<String> = live.ids().map(str::to_string).collect();
        ids.extend(
            self.sandbox_manager
                .live_sessions()
                .await
                .ids()
                .map(str::to_string),
        );
        let mut candidates = Vec::new();
        for session_id in ids {
            if self.cli_manager.get(&session_id).await.is_some() {
                let session_dir = unified_session_dir_path(&self.tddy_data_dir, &session_id);
                let kind = if session_runs_in_tmux(&self.fs, &session_dir) {
                    ShutdownCandidateKind::TmuxRunMain
                } else {
                    ShutdownCandidateKind::PtyMain
                };
                candidates.push(ShutdownCandidate {
                    session_id: session_id.clone(),
                    kind,
                });
            }
            if self.cli_manager.process_tab(&session_id).await.is_some() {
                candidates.push(ShutdownCandidate {
                    session_id: session_id.clone(),
                    kind: ShutdownCandidateKind::ProcessTab,
                });
            }
            if let Some(state) = self.sandbox_manager.get(&session_id).await {
                if state.runner_pid().is_some() {
                    candidates.push(ShutdownCandidate {
                        session_id: session_id.clone(),
                        kind: ShutdownCandidateKind::SandboxRunner,
                    });
                }
            }
        }
        candidates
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
