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
//! - its process tree's CPU time: a [`ProcessReader`] walk over the session's process roots.
//!
//! Remote-target sessions are not watched: no process of theirs runs here.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_agent_launch::terminate_capture::{freeze_captures_dir, CaptureAnnouncer};
use tddy_daemon_kernel::config::{FreezeWatchdogConfig, FREEZE_WATCHDOG_TICK};
use tddy_metrics_api::api::ProcessReader;
use tddy_process_capture_api::api::{
    AgentCapturer, CaptureRequest, CaptureTrigger, DEFAULT_TOOL_TIMEOUT,
};
use tddy_session_activity::freeze_watchdog::{FreezeVerdict, FreezeWatchdog, Observation};
use tddy_session_activity::idle_transitions::phase_of;
use tddy_task_api::api::{Retention, TaskBody, TaskContext, TaskHandle, TaskSpec, TaskStatus};
use tddy_task_handle::task_log::LogStream;
use tokio::task::JoinHandle;

use super::DaemonSessionHost;
use crate::terminal_session_adapter::DaemonTerminalSessionStore;

/// The task kind a watchdog capture runs as: kept 24 h, with a line log, beside the
/// `terminate_session` tasks in Tasks.
pub const CAPTURE_TASK_KIND: &str = "capture_agent";

/// The `capture_agent` task's body: capture the flagged session's agent root in depth and its
/// tree shallowly, then tell the operator where. It never signals anything: a flagged agent is
/// evidence to read, and the operator decides what ends it.
struct QuietCapture {
    sessions: DaemonTerminalSessionStore,
    data_dir: PathBuf,
    session_id: String,
    into: PathBuf,
    budget: Duration,
    announce: Option<CaptureAnnouncer>,
    capturer: Arc<dyn AgentCapturer>,
}

impl QuietCapture {
    fn log(&self, ctx: &TaskContext, line: String) {
        if let Some(log) = ctx.log() {
            log.append(LogStream::Info, &line);
        }
        log::info!(target: "tddy_daemon::freeze_watchdog", "{line}");
    }

    /// The agent root to capture: the first of the session's process roots — its agent's own
    /// pid (the tmux pane's for a tmux run), which the rest of the tree descends from. `None`
    /// when nothing local of the session is left: the verdict outlived its agent.
    async fn capture_root(&self) -> Option<u32> {
        self.sessions
            .session_process_roots(&self.data_dir)
            .await
            .into_iter()
            .find(|roots| roots.session_id == self.session_id)
            .and_then(|roots| roots.pids.into_iter().next())
    }
}

#[async_trait]
impl TaskBody for QuietCapture {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let Some(root_pid) = self.capture_root().await else {
            self.log(
                &ctx,
                format!("{}: nothing local left to capture", self.session_id),
            );
            return TaskStatus::Completed { exit_code: None };
        };
        let request = CaptureRequest {
            root_pid,
            trigger: CaptureTrigger::QuietTooLong,
            out_dir_parent: self.into.clone(),
            budget: self.budget,
            tool_timeout: DEFAULT_TOOL_TIMEOUT.min(self.budget),
        };
        let cancel = ctx.cancel_token();
        let report = tokio::select! {
            () = cancel.cancelled() => {
                self.log(&ctx, format!("{}: capture abandoned", self.session_id));
                return TaskStatus::Cancelled;
            }
            report = self.capturer.capture(request) => match report {
                Ok(report) => report,
                Err(error) => {
                    self.log(&ctx, format!("{}: capture failed: {error}", self.session_id));
                    return TaskStatus::Completed { exit_code: None };
                }
            },
        };
        self.log(
            &ctx,
            format!(
                "{}: captured {root_pid} to {}",
                self.session_id,
                report.dir.display()
            ),
        );
        for tool in &report.tools {
            self.log(
                &ctx,
                format!(
                    "{}: capture {}: {:?}",
                    self.session_id, tool.name, tool.status
                ),
            );
        }
        log::warn!(
            target: "tddy_daemon::freeze_watchdog",
            "{}: captured {root_pid} to {}",
            self.session_id,
            report.dir.display()
        );
        ctx.set_result(serde_json::json!({"capture_path": report.dir}).to_string());
        if let Some(announce) = &self.announce {
            announce
                .publish(
                    CaptureTrigger::QuietTooLong.label(),
                    root_pid,
                    report.dir.clone(),
                )
                .await;
        }
        TaskStatus::Completed { exit_code: None }
    }
}

impl DaemonSessionHost {
    /// The owner and label of `session_id`, for a capture notification: the first configured OS
    /// user whose sessions base holds the session's directory — the rule the host roster
    /// publishes by — named the way `ListSessions` names it. `None` when no configured user's
    /// base holds it: a notification naming no owner would reach nobody.
    fn freeze_watchdog_owner(&self, session_id: &str) -> Option<(String, String)> {
        for mapping in self.config.users.snapshot() {
            let base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
                &mapping.os_user,
                Some(&self.tddy_data_dir),
            )?;
            if !tddy_core::session_lifecycle::unified_session_dir_path(&base, session_id).is_dir() {
                continue;
            }
            let label =
                tddy_session_activity::session_notification_publishing::resolve_session_label(
                    &self.fs,
                    Some(self.coding_agents.agents()),
                    &base,
                    session_id,
                );
            return Some((mapping.os_user, label));
        }
        None
    }

    /// An [`Observation`] at `at` of every live local session this host holds, its CPU time read
    /// through `processes`.
    pub async fn freeze_observations(
        &self,
        processes: &dyn ProcessReader,
        at: Instant,
    ) -> Vec<(String, Observation)> {
        let live: Vec<String> = self
            .cli_manager
            .live_agent_sessions()
            .await
            .ids()
            .map(str::to_string)
            .collect();
        // The roots the metrics sampler walks, computed once per tick rather than per session.
        let roots: HashMap<String, Vec<u32>> = self
            .terminal_sessions()
            .session_process_roots(&self.tddy_data_dir)
            .await
            .into_iter()
            .map(|roots| (roots.session_id, roots.pids))
            .collect();
        let mut observations = Vec::new();
        for session_id in live {
            let session_dir = tddy_core::session_lifecycle::unified_session_dir_path(
                &self.tddy_data_dir,
                &session_id,
            );
            let metadata = match tddy_core::session_metadata::read_session_metadata_on(
                &*self.fs,
                &session_dir,
            ) {
                Ok(metadata) => metadata,
                Err(error) => {
                    log::debug!(
                        target: "tddy_session_lifecycle",
                        "freeze watchdog: {session_id}: `.session.yaml` unreadable, skipping: {error}"
                    );
                    continue;
                }
            };
            // The agent runs on another host: the local process is only the transport client,
            // and no local tree of it could go quiet.
            if metadata.target.is_some() {
                continue;
            }
            let pty_end_offset = self
                .cli_manager
                .get(&session_id)
                .await
                .and_then(|main| main.capture.lock().ok().map(|capture| capture.end_offset()))
                .unwrap_or(0);
            let pids = roots.get(&session_id).cloned().unwrap_or_default();
            let tree_cpu_seconds = if pids.is_empty() {
                0.0
            } else {
                match processes.walk(&pids) {
                    Ok(tree) => tree.cpu_seconds(),
                    Err(error) => {
                        log::debug!(
                            target: "tddy_session_lifecycle",
                            "freeze watchdog: {session_id}: process tree walk failed: {error}"
                        );
                        0.0
                    }
                }
            };
            observations.push((
                session_id,
                Observation {
                    phase: phase_of(metadata.activity_status.as_deref()),
                    last_report_at: Some(metadata.updated_at),
                    pty_end_offset,
                    tree_cpu_seconds,
                    at,
                },
            ));
        }
        observations
    }

    /// One watchdog tick at `at`: observe every live local session, forget those no longer live,
    /// and start a capture of each flagged one. Answers the capture tasks it started.
    pub async fn tick_freeze_watchdog(
        &self,
        watchdog: &mut FreezeWatchdog,
        processes: &dyn ProcessReader,
        at: Instant,
    ) -> Vec<Arc<TaskHandle>> {
        let observations = self.freeze_observations(processes, at).await;
        let mut tasks = Vec::new();
        for (session_id, observation) in &observations {
            if let Some(verdict) = watchdog.observe(session_id, observation.clone()) {
                tasks.push(self.spawn_quiet_capture(&verdict).await);
            }
        }
        let live: Vec<String> = observations
            .iter()
            .map(|(session_id, _)| session_id.clone())
            .collect();
        for watched in watchdog.watched() {
            if !live.contains(&watched) {
                watchdog.forget(&watched);
            }
        }
        tasks
    }

    /// Start the kept `capture_agent` task capturing `verdict`'s session — its agent root in depth,
    /// its tree shallowly, within the configured capture budget — which publishes the capture as an
    /// `AgentCaptured` notification when it is written.
    pub async fn spawn_quiet_capture(&self, verdict: &FreezeVerdict) -> Arc<TaskHandle> {
        let session_dir = tddy_core::session_lifecycle::unified_session_dir_path(
            &self.tddy_data_dir,
            &verdict.session_id,
        );
        let announce =
            self.freeze_watchdog_owner(&verdict.session_id)
                .and_then(|(os_user, label)| {
                    self.installs
                        .session_notification_bus
                        .clone()
                        .map(|bus| CaptureAnnouncer {
                            bus,
                            session_id: verdict.session_id.clone(),
                            os_user,
                            label,
                        })
                });
        if announce.is_none() {
            log::warn!(
                target: "tddy_daemon::freeze_watchdog",
                "{}: no owning OS user holds it: capturing without telling the operator",
                verdict.session_id
            );
        }
        self.task_registry
            .spawn_with(
                Box::new(QuietCapture {
                    sessions: self.terminal_sessions(),
                    data_dir: self.tddy_data_dir.clone(),
                    session_id: verdict.session_id.clone(),
                    into: freeze_captures_dir(&session_dir),
                    budget: self.config.session_stop.capture_budget(),
                    announce,
                    capturer: Arc::clone(&self.ports.agent_capturer),
                }),
                TaskSpec {
                    kind: CAPTURE_TASK_KIND.to_string(),
                    session_id: verdict.session_id.clone(),
                    retention: Retention::Kept,
                    with_log: true,
                    ..Default::default()
                },
            )
            .await
    }
}

/// Run the watchdog on `host` every [`tddy_daemon_kernel::config::FREEZE_WATCHDOG_TICK`] while
/// the daemon runs, as `config` says. `None` when it is turned off.
pub fn spawn_freeze_watchdog(
    host: Arc<DaemonSessionHost>,
    config: &FreezeWatchdogConfig,
    processes: Arc<dyn ProcessReader>,
) -> Option<JoinHandle<()>> {
    if !config.enabled {
        return None;
    }
    let quiet = config.quiet();
    Some(tokio::spawn(async move {
        let mut watchdog = FreezeWatchdog::new(quiet);
        let mut ticker = tokio::time::interval(FREEZE_WATCHDOG_TICK);
        ticker.tick().await; // consume the immediate first tick
        loop {
            ticker.tick().await;
            host.tick_freeze_watchdog(&mut watchdog, processes.as_ref(), Instant::now())
                .await;
        }
    }))
}
