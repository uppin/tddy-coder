//! Every per-session stop runs as a `terminate_session` task (`#hard-stop` 1/5).
//!
//! The task SIGTERMs the session's [`StopTarget`], waits up to its grace for it to exit — checking
//! all the while that the pid still names the process that started when the agent did — and
//! SIGKILLs it, with its own process group when it leads one ([`group_to_kill`]), if it is still
//! running when the grace runs out. Cancelling the task kills at once. Its line log names each
//! step; it is kept 24 h, so the Tasks page and `ListTasks` show how every stop went.
//!
//! The agent's pid is never put in this task's own `pid_slot`: the registry's cancel safety net
//! signals that slot, and would race the task's own escalation.
//!
//! [`group_to_kill`]: crate::stop_target::group_to_kill
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_service::proto::session::StopOutcome;
use tddy_task::{
    Retention, TaskBody, TaskContext, TaskHandle, TaskLabels, TaskRegistry, TaskSpec, TaskStatus,
};

use crate::stop_target::{ProcessRole, StopTarget};
use crate::terminate_capture::CaptureStep;

mod exit;

/// The task kind every session stop runs as.
pub const TERMINATE_TASK_KIND: &str = "terminate_session";

/// The label naming what stopped the session.
pub const LABEL_STOP_CAUSE: &str = "stop_cause";

/// How often a running agent is checked for having ended while its grace runs. This is the
/// process probe's own cadence, not a test sleep: no test asserts on it.
const POLL: Duration = Duration::from_millis(50);

/// What stopped a session, carried as [`LABEL_STOP_CAUSE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopCause {
    /// The web Terminate, `SignalSession` SIGTERM/SIGKILL, or the `TerminateSession` tool.
    Terminate,
    /// `CloseSession` ending the session's main.
    Close,
    /// `DeleteSession`, before anything else the session holds is stopped.
    Delete,
    /// A project's delete or update ending its sessions.
    ProjectDelete,
    /// The daemon shutting down (`#hard-stop` 3/5).
    Shutdown,
}

impl StopCause {
    /// The label value: `terminate`, `close`, `delete`, `project_delete`, `shutdown`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Terminate => "terminate",
            Self::Close => "close",
            Self::Delete => "delete",
            Self::ProjectDelete => "project_delete",
            Self::Shutdown => "shutdown",
        }
    }
}

/// How a stopped agent ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminationOutcome {
    /// It exited `after` its SIGTERM, within the grace.
    ExitedOnSigterm { after: Duration },
    /// It was still running when `grace` ran out, and was SIGKILLed — after being captured into
    /// `capture`, when a capture was taken and finished within its budget (`#hard-stop` 2/5).
    KilledAfterGrace {
        grace: Duration,
        capture: Option<PathBuf>,
    },
    /// The task was cancelled, which kills at once.
    KilledOnCancel,
    /// Nothing was running when the stop reached it.
    AlreadyGone,
}

impl TerminationOutcome {
    /// The outcome as `SignalSessionResponse.outcome` carries it.
    #[must_use]
    pub fn to_proto(&self) -> StopOutcome {
        match self {
            Self::ExitedOnSigterm { .. } => StopOutcome::ExitedOnSigterm,
            Self::KilledAfterGrace { .. } => StopOutcome::KilledAfterGrace,
            Self::KilledOnCancel => StopOutcome::KilledOnCancel,
            Self::AlreadyGone => StopOutcome::AlreadyGone,
        }
    }

    /// The capture the kill was preceded by, for the task result's `capture_path`
    /// (`#hard-stop` 2/5): `Some` only for a `KilledAfterGrace` whose capture finished.
    #[must_use]
    pub fn capture_path(&self) -> Option<&PathBuf> {
        match self {
            Self::KilledAfterGrace { capture, .. } => capture.as_ref(),
            _ => None,
        }
    }

    /// How long the agent took to exit after SIGTERM, for the task result's `after_ms`.
    #[must_use]
    pub fn after_ms(&self) -> Option<u128> {
        match self {
            Self::ExitedOnSigterm { after } => Some(after.as_millis()),
            _ => None,
        }
    }

    /// The grace the task waited out, for the task result's `grace_ms`.
    #[must_use]
    pub fn grace_ms(&self) -> Option<u128> {
        match self {
            Self::KilledAfterGrace { grace, .. } => Some(grace.as_millis()),
            _ => None,
        }
    }

    /// The outcome's short name on the wire: the task result and the `TerminateSession`
    /// tool answer spell it `KILLED_AFTER_GRACE`, not the proto's `STOP_OUTCOME_*` form.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::ExitedOnSigterm { .. } => "EXITED_ON_SIGTERM",
            Self::KilledAfterGrace { .. } => "KILLED_AFTER_GRACE",
            Self::KilledOnCancel => "KILLED_ON_CANCEL",
            Self::AlreadyGone => "ALREADY_GONE",
        }
    }

    /// Parse a task result back: the name plus the measured spans and capture directory
    /// [`run`](TaskBody::run) reports. A result that names only the outcome (from before the
    /// spans were reported) parses with zero spans, like [`from_name`](Self::from_name).
    fn from_result(value: &serde_json::Value) -> Option<Self> {
        let name = value.get("outcome")?.as_str()?;
        let millis = |field: &str| value.get(field)?.as_u64().map(Duration::from_millis);
        match name {
            "EXITED_ON_SIGTERM" => Some(Self::ExitedOnSigterm {
                after: millis("after_ms")?,
            }),
            "KILLED_AFTER_GRACE" => Some(Self::KilledAfterGrace {
                grace: millis("grace_ms")?,
                capture: value
                    .get("capture_path")
                    .and_then(|path| path.as_str())
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from),
            }),
            _ => Self::from_name(name),
        }
    }

    /// Parse [`name`](Self::name) back. The wire carries no spans, so a parsed timed
    /// outcome reports zero — the task's line log holds the measured one.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "EXITED_ON_SIGTERM" => Some(Self::ExitedOnSigterm {
                after: Duration::ZERO,
            }),
            "KILLED_AFTER_GRACE" => Some(Self::KilledAfterGrace {
                grace: Duration::ZERO,
                capture: None,
            }),
            "KILLED_ON_CANCEL" => Some(Self::KilledOnCancel),
            "ALREADY_GONE" => Some(Self::AlreadyGone),
            _ => None,
        }
    }
}

/// The `terminate_session` task's body: SIGTERM, the grace, a capture of an agent still running
/// (`#hard-stop` 2/5), SIGKILL.
pub struct TerminateAgent {
    /// The filesystem the stopped session's records are read through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub target: StopTarget,
    pub grace: Duration,
    pub cli: Arc<tddy_cli_sessions::cli_session_manager::CliSessionManager>,
    /// The session being stopped, for the task's line log.
    pub session_id: String,
    /// How an agent still running when the grace runs out is captured before the kill; `None`
    /// kills it uncaptured (a SIGKILL the caller asked for, which has no grace).
    pub capture: Option<CaptureStep>,
}

/// How the capture step ended.
enum CaptureEnd {
    /// The capture finished: the directory it wrote.
    Captured(PathBuf),
    /// No capture: none set, nothing to capture, or the capture did not finish in time.
    Uncaptured,
    /// A cancel abandoned the capture: the caller kills at once.
    Cancelled,
}

#[async_trait]
impl TaskBody for TerminateAgent {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let outcome = self.terminate(&ctx).await;
        ctx.set_result(
            serde_json::json!({
                "outcome": outcome.name(),
                "after_ms": outcome.after_ms(),
                "grace_ms": outcome.grace_ms(),
                "capture_path": outcome.capture_path(),
            })
            .to_string(),
        );
        TaskStatus::Completed { exit_code: None }
    }
}

impl TerminateAgent {
    /// SIGTERM the target, wait the grace for it to exit (a cancel kills at once), then SIGKILL
    /// what is still running — each step on the task's line log.
    async fn terminate(&self, ctx: &TaskContext) -> TerminationOutcome {
        let started = tokio::time::Instant::now();
        if !self.target.is_running(&self.cli).await {
            self.log(ctx, format!("{}: already gone", self.session_id));
            return TerminationOutcome::AlreadyGone;
        }
        self.send_sigterm(ctx).await;
        let deadline = started + self.grace;
        let cancel = ctx.cancel_token();
        loop {
            tokio::select! {
                () = cancel.cancelled() => {
                    self.log(ctx, format!("{}: cancelled; SIGKILL now", self.session_id));
                    self.kill_and_await_exit(ctx).await;
                    return TerminationOutcome::KilledOnCancel;
                }
                () = tokio::time::sleep_until(deadline) => {
                    break;
                }
                () = tokio::time::sleep(POLL) => {
                    if !self.target.is_running(&self.cli).await {
                        let after = started.elapsed();
                        self.log(ctx, format!("{}: exited after {:.1}s", self.session_id, after.as_secs_f64()));
                        return TerminationOutcome::ExitedOnSigterm { after };
                    }
                }
            }
        }
        if !self.target.is_running(&self.cli).await {
            let after = started.elapsed();
            self.log(
                ctx,
                format!(
                    "{}: exited after {:.1}s",
                    self.session_id,
                    after.as_secs_f64()
                ),
            );
            return TerminationOutcome::ExitedOnSigterm { after };
        }
        let capture = match self.capture_before_kill(ctx).await {
            CaptureEnd::Captured(dir) => Some(dir),
            CaptureEnd::Uncaptured => None,
            CaptureEnd::Cancelled => {
                self.kill_and_await_exit(ctx).await;
                return TerminationOutcome::KilledOnCancel;
            }
        };
        self.kill_and_await_exit(ctx).await;
        TerminationOutcome::KilledAfterGrace {
            grace: self.grace,
            capture,
        }
    }

    /// Capture an agent still running when the grace ran out, within the capture step's budget —
    /// [`Uncaptured`](CaptureEnd::Uncaptured) when no step is set, the target names no pid, or
    /// the capture did not finish before its budget ran out. A cancel abandons the capture at
    /// once ([`Cancelled`](CaptureEnd::Cancelled)), and the caller kills at once.
    async fn capture_before_kill(&self, ctx: &TaskContext) -> CaptureEnd {
        let pid = match &self.target {
            StopTarget::Process { pid, .. } => *pid,
            StopTarget::ProcessTab { .. } => {
                self.log_grace_ran_out(ctx);
                return CaptureEnd::Uncaptured;
            }
        };
        let Some(step) = self.capture.as_ref() else {
            self.log_grace_ran_out(ctx);
            return CaptureEnd::Uncaptured;
        };
        if step.budget.is_zero() {
            self.log_grace_ran_out(ctx);
            return CaptureEnd::Uncaptured;
        }
        self.log(
            ctx,
            format!(
                "{}: grace ran out; capturing {pid} (budget {:.0}s)",
                self.session_id,
                step.budget.as_secs_f64()
            ),
        );
        let request = tddy_process_capture::CaptureRequest {
            root_pid: pid,
            trigger: tddy_process_capture::CaptureTrigger::StopGraceExpired,
            out_dir_parent: step.into.clone(),
            budget: step.budget,
            tool_timeout: step.budget.min(tddy_process_capture::DEFAULT_TOOL_TIMEOUT),
        };
        let cancel = ctx.cancel_token();
        let report = tokio::select! {
            () = cancel.cancelled() => {
                self.log(ctx, format!("{}: capture abandoned", self.session_id));
                return CaptureEnd::Cancelled;
            }
            report = tokio::time::timeout(step.budget, step.capturer.capture(request)) => match report {
                Ok(Ok(report)) => report,
                Ok(Err(e)) => {
                    self.log(ctx, format!("{}: capture failed: {e}", self.session_id));
                    return CaptureEnd::Uncaptured;
                }
                Err(_) => {
                    self.log(
                        ctx,
                        format!(
                            "{}: capture outlasted its budget; SIGKILL now",
                            self.session_id
                        ),
                    );
                    return CaptureEnd::Uncaptured;
                }
            },
        };
        self.log(
            ctx,
            format!(
                "{}: captured {pid} to {}",
                self.session_id,
                report.dir.display()
            ),
        );
        for tool in &report.tools {
            self.log(
                ctx,
                format!(
                    "{}: capture {}: {:?}",
                    self.session_id, tool.name, tool.status
                ),
            );
        }
        log::warn!(
            target: "tddy_daemon::terminate_session",
            "{}: captured {pid} to {}",
            self.session_id,
            report.dir.display()
        );
        if let Some(announce) = &step.announce {
            announce
                .publish(report.trigger.label(), pid, report.dir.clone())
                .await;
        }
        CaptureEnd::Captured(report.dir)
    }

    /// SIGTERM the target: a tmux run's pane only after its tmux session is killed (its agent
    /// outlives a bare session kill when it ignores SIGHUP), a process tab through its holder,
    /// any other process directly.
    async fn send_sigterm(&self, ctx: &TaskContext) {
        match &self.target {
            StopTarget::Process { pid, role, .. } => match role {
                ProcessRole::TmuxPane {
                    os_user,
                    tmux_session,
                } => {
                    kill_tmux_session_blocking(os_user, tmux_session).await;
                    self.log(
                        ctx,
                        format!(
                            "{}: tmux session {tmux_session:?} killed; SIGTERM {pid}",
                            self.session_id
                        ),
                    );
                    crate::supervised_signal::signal_user_process(
                        &self.fs,
                        os_user,
                        *pid,
                        libc::SIGTERM,
                    )
                    .await;
                    self.log(ctx, format!("{}: SIGTERM {pid}", self.session_id));
                }
                ProcessRole::SupervisedPtyMain { socket_path } => {
                    let _ = crate::supervised_signal::deliver_supervised_signal(
                        socket_path,
                        *pid,
                        &self.session_id,
                        libc::SIGTERM,
                    )
                    .await;
                    self.log(ctx, format!("{}: SIGTERM {pid}", self.session_id));
                }
                ProcessRole::PtyMain | ProcessRole::SandboxRunner => {
                    signal_pid(*pid, libc::SIGTERM);
                    self.log(ctx, format!("{}: SIGTERM {pid}", self.session_id));
                }
            },
            StopTarget::ProcessTab { session_id } => {
                if self
                    .cli
                    .signal_process_tab(session_id, libc::SIGTERM)
                    .await
                    .is_err()
                {
                    self.log(
                        ctx,
                        format!("{session_id}: process tab already gone at SIGTERM"),
                    );
                } else {
                    self.log(ctx, format!("{session_id}: SIGTERM its process tab"));
                }
            }
        }
        self.log(
            ctx,
            format!(
                "{}: waiting out the {:.0}s grace",
                self.session_id,
                self.grace.as_secs_f64()
            ),
        );
    }

    /// SIGKILL the target's pid while it still names the agent, plus the agent's own process
    /// group when it leads one — and a process tab through its holder.
    async fn kill_now(&self, ctx: &TaskContext) {
        match &self.target {
            StopTarget::Process { pid, role, .. } => {
                for line in crate::supervised_signal::kill_process_target(
                    &self.fs,
                    &self.session_id,
                    *pid,
                    role,
                )
                .await
                {
                    self.log(ctx, line);
                }
            }
            StopTarget::ProcessTab { session_id } => {
                if self
                    .cli
                    .signal_process_tab(session_id, libc::SIGKILL)
                    .await
                    .is_err()
                {
                    self.log(
                        ctx,
                        format!("{session_id}: process tab already gone at SIGKILL"),
                    );
                } else {
                    self.log(ctx, format!("{session_id}: SIGKILL its process tab"));
                }
            }
        }
    }

    /// The line an uncaptured kill logs when the grace runs out (`#hard-stop` 1/5).
    fn log_grace_ran_out(&self, ctx: &TaskContext) {
        self.log(
            ctx,
            format!(
                "{}: grace of {:.0}s ran out; SIGKILL now",
                self.session_id,
                self.grace.as_secs_f64()
            ),
        );
    }

    /// One line on the task's line log, when it was spawned with one.
    fn log(&self, ctx: &TaskContext, line: String) {
        if let Some(log) = ctx.log() {
            log.append(tddy_task::LogStream::Info, &line);
        }
        log::info!(target: "tddy_daemon::terminate_session", "{line}");
    }
}

/// `kill(pid, signal)`, ignoring whether it landed: the wait loop reads whether the target is
/// still running, which is the only answer that matters.
fn signal_pid(pid: u32, signal: libc::c_int) {
    unsafe {
        libc::kill(pid as libc::pid_t, signal);
    }
}

/// Kill `os_user`'s tmux session `name` off the async runtime: `tmux kill-session` blocks, and a
/// kill that fails is logged — the pane SIGTERM below still runs, so a session the kill missed
/// is still ended.
async fn kill_tmux_session_blocking(os_user: &str, name: &str) {
    let (user, session) = (os_user.to_string(), name.to_string());
    let (kill_user, kill_session) = (user.clone(), session.clone());
    match tokio::task::spawn_blocking(move || {
        tddy_cli_sessions::tmux::kill_tmux_session(&kill_user, &kill_session)
    })
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::warn!(
            target: "tddy_daemon::terminate_session",
            "could not kill tmux session {session:?} of {user}: {error}"
        ),
        Err(error) => log::warn!(
            target: "tddy_daemon::terminate_session",
            "the kill of tmux session {session:?} of {user} did not finish: {error}"
        ),
    }
}

/// Spawn the `terminate_session` task stopping `target` — kept, with a line log, owned by
/// `session_id` and labelled with `cause` — and return its handle.
pub async fn spawn_termination(
    registry: &TaskRegistry,
    session_id: &str,
    cause: StopCause,
    body: TerminateAgent,
) -> Arc<TaskHandle> {
    // A stopped session's token file is no longer renewed.
    crate::agent_token_renewal::cancel_session_token_file_renewal(registry, session_id).await;
    registry
        .spawn_with(
            body,
            TaskSpec {
                kind: TERMINATE_TASK_KIND.to_string(),
                session_id: session_id.to_string(),
                labels: TaskLabels(BTreeMap::from([(
                    LABEL_STOP_CAUSE.to_string(),
                    cause.label().to_string(),
                )])),
                retention: Retention::Kept,
                with_log: true,
                ..Default::default()
            },
        )
        .await
}

/// The capture directory a finished termination task reports, when its kill was preceded by
/// one (`#hard-stop` 2/5): the task result's `capture_path`, `None` when the result names none.
pub async fn termination_capture_path(handle: &TaskHandle) -> Option<PathBuf> {
    let json = handle.result_json.lock().ok()?.clone()?;
    let value: serde_json::Value = serde_json::from_str(&json).ok()?;
    value
        .get("capture_path")
        .and_then(|path| path.as_str())
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// Wait for a termination task to end, and read how its agent ended.
pub async fn termination_outcome(handle: &TaskHandle) -> Result<TerminationOutcome, String> {
    let mut watch = handle.status_watch();
    loop {
        if watch.borrow().is_terminal() {
            break;
        }
        watch
            .changed()
            .await
            .map_err(|_| "the termination task ended without reporting".to_string())?;
    }
    // The result carries the outcome's name plus its measured spans (`after_ms`, `grace_ms`)
    // and the capture directory (`capture_path`): the task's own report, not the wire — the
    // proto still carries only the name, so a parsed `to_proto` keeps reporting that.
    // A result from before the spans were reported (name only) still parses, with zero spans.
    let json = handle
        .result_json
        .lock()
        .map_err(|_| "the termination task's result is unreadable".to_string())?
        .clone()
        .ok_or_else(|| "the termination task reported no outcome".to_string())?;
    let value: serde_json::Value = serde_json::from_str(&json)
        .map_err(|e| format!("the termination task's outcome is not JSON: {e}"))?;
    match value.get("outcome").and_then(|outcome| outcome.as_str()) {
        Some(name) => {
            TerminationOutcome::from_result(&value).or_else(|| TerminationOutcome::from_name(name))
        }
        None => None,
    }
    .ok_or_else(|| {
        let name = value
            .get("outcome")
            .and_then(|outcome| outcome.as_str())
            .unwrap_or_default();
        format!("the termination task reported an unknown outcome: {name}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_way_an_agent_ends_maps_to_its_stop_outcome() {
        // Given each way a termination ends
        let mapped = [
            TerminationOutcome::ExitedOnSigterm {
                after: Duration::from_millis(300),
            }
            .to_proto(),
            TerminationOutcome::KilledAfterGrace {
                grace: Duration::from_secs(30),
                capture: None,
            }
            .to_proto(),
            TerminationOutcome::KilledOnCancel.to_proto(),
            TerminationOutcome::AlreadyGone.to_proto(),
        ];

        // Then each reads as its own outcome on the wire
        assert_eq!(
            mapped,
            [
                StopOutcome::ExitedOnSigterm,
                StopOutcome::KilledAfterGrace,
                StopOutcome::KilledOnCancel,
                StopOutcome::AlreadyGone,
            ]
        );
    }

    #[test]
    fn every_outcome_name_parses_back_to_itself() {
        // Given each way a termination ends
        let outcomes = [
            TerminationOutcome::ExitedOnSigterm {
                after: Duration::from_millis(300),
            },
            TerminationOutcome::KilledAfterGrace {
                grace: Duration::from_secs(30),
                capture: None,
            },
            TerminationOutcome::KilledOnCancel,
            TerminationOutcome::AlreadyGone,
        ];

        // Then each name parses back to the same outcome, with a zero span: the wire
        // carries only the name, and the task's line log holds the measured span
        let parsed: Vec<TerminationOutcome> = outcomes
            .iter()
            .map(|outcome| {
                TerminationOutcome::from_name(outcome.name())
                    .unwrap_or_else(|| panic!("the name {:?} did not parse", outcome.name()))
            })
            .collect();
        assert_eq!(
            parsed,
            [
                TerminationOutcome::ExitedOnSigterm {
                    after: Duration::ZERO,
                },
                TerminationOutcome::KilledAfterGrace {
                    grace: Duration::ZERO,
                    capture: None,
                },
                TerminationOutcome::KilledOnCancel,
                TerminationOutcome::AlreadyGone,
            ]
        );
        assert_eq!(
            TerminationOutcome::from_name("STOP_OUTCOME_KILLED_ON_CANCEL"),
            None
        );
    }

    #[test]
    fn every_stop_cause_has_its_own_label() {
        // Then the label tells the causes apart
        assert_eq!(
            [
                StopCause::Terminate.label(),
                StopCause::Close.label(),
                StopCause::Delete.label(),
                StopCause::ProjectDelete.label(),
                StopCause::Shutdown.label(),
            ],
            ["terminate", "close", "delete", "project_delete", "shutdown"]
        );
    }
}
