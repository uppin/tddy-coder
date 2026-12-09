//! The freeze watchdog's daemon side (`#hard-stop` 4/5): it gathers an [`Observation`] of each
//! live local session, feeds the state machine
//! ([`tddy_session_activity::freeze_watchdog::FreezeWatchdog`]), and captures each flagged session
//! in a kept `capture_agent` task, through the freeze capture with trigger `quiet-too-long`, then
//! tells the operator with an AttentionRequired `AgentCaptured` notification. It never signals the
//! agent.
//!
//! What it observes of a session:
//! - its phase and last hook report: `.session.yaml`'s `activity_status` and `updated_at`;
//! - its main terminal's output: the capture's `end_offset`;
//! - its process tree's CPU time: `ProcessTree::walk` over the session's process roots.
//!
//! Remote-target sessions are not watched: no process of theirs runs here.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md

use std::sync::Arc;
use std::time::Instant;

use tddy_daemon_kernel::config::FreezeWatchdogConfig;
use tddy_session_activity::freeze_watchdog::{FreezeVerdict, FreezeWatchdog, Observation};
use tddy_task::TaskHandle;
use tokio::task::JoinHandle;

use super::DaemonSessionHost;

/// The task kind a watchdog capture runs as: kept 24 h, with a line log, beside the
/// `terminate_session` tasks in Tasks.
pub const CAPTURE_TASK_KIND: &str = "capture_agent";

impl DaemonSessionHost {
    /// An [`Observation`] at `at` of every live local session this host holds.
    pub async fn freeze_observations(&self, at: Instant) -> Vec<(String, Observation)> {
        // TODO(freeze-watchdog): implement
        let _ = at;
        todo!("freeze_observations")
    }

    /// One watchdog tick at `at`: observe every live local session, forget those no longer live,
    /// and start a capture of each flagged one. Answers the capture tasks it started.
    pub async fn tick_freeze_watchdog(
        &self,
        watchdog: &mut FreezeWatchdog,
        at: Instant,
    ) -> Vec<Arc<TaskHandle>> {
        // TODO(freeze-watchdog): implement
        let _ = (watchdog, at);
        todo!("tick_freeze_watchdog")
    }

    /// Start the kept `capture_agent` task capturing `verdict`'s session — its agent root in depth,
    /// its tree shallowly, within the configured capture budget — which publishes the capture as an
    /// `AgentCaptured` notification when it is written.
    pub async fn spawn_quiet_capture(&self, verdict: &FreezeVerdict) -> Arc<TaskHandle> {
        // TODO(freeze-watchdog): implement
        let _ = verdict;
        todo!("spawn_quiet_capture")
    }
}

/// Run the watchdog on `host` every [`tddy_daemon_kernel::config::FREEZE_WATCHDOG_TICK`] while
/// the daemon runs, as `config` says. `None` when it is turned off.
pub fn spawn_freeze_watchdog(
    host: Arc<DaemonSessionHost>,
    config: &FreezeWatchdogConfig,
) -> Option<JoinHandle<()>> {
    // TODO(freeze-watchdog): implement
    let _ = (host, config);
    todo!("spawn_freeze_watchdog")
}
