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

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_service::proto::session::StopOutcome;
use tddy_task::{TaskBody, TaskContext, TaskHandle, TaskRegistry, TaskStatus};

use crate::stop_target::StopTarget;

/// The task kind every session stop runs as.
pub const TERMINATE_TASK_KIND: &str = "terminate_session";

/// The label naming what stopped the session.
pub const LABEL_STOP_CAUSE: &str = "stop_cause";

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
}

impl StopCause {
    /// The label value: `terminate`, `close`, `delete`, `project_delete`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Terminate => "terminate",
            Self::Close => "close",
            Self::Delete => "delete",
            Self::ProjectDelete => "project_delete",
        }
    }
}

/// How a stopped agent ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminationOutcome {
    /// It exited `after` its SIGTERM, within the grace.
    ExitedOnSigterm { after: Duration },
    /// It was still running when `grace` ran out, and was SIGKILLed.
    KilledAfterGrace { grace: Duration },
    /// The task was cancelled, which kills at once.
    KilledOnCancel,
    /// Nothing was running when the stop reached it.
    AlreadyGone,
}

impl TerminationOutcome {
    /// The outcome as `SignalSessionResponse.outcome` carries it.
    #[must_use]
    pub fn to_proto(&self) -> StopOutcome {
        // TODO(terminate-task): implement
        todo!("TerminationOutcome::to_proto")
    }
}

/// The `terminate_session` task's body: SIGTERM, the grace, SIGKILL.
pub struct TerminateAgent {
    pub target: StopTarget,
    pub grace: Duration,
    pub cli: Arc<tddy_cli_sessions::cli_session_manager::CliSessionManager>,
}

#[async_trait]
impl TaskBody for TerminateAgent {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        // TODO(terminate-task): implement — SIGTERM, wait the grace (cancel = SIGKILL now),
        // SIGKILL pid + own group, log each step, set the outcome as the task's result.
        let _ = ctx;
        todo!("TerminateAgent::run")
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
    // TODO(terminate-task): implement
    let _ = (registry, session_id, cause, body);
    todo!("spawn_termination")
}

/// Wait for a termination task to end, and read how its agent ended.
pub async fn termination_outcome(handle: &TaskHandle) -> Result<TerminationOutcome, String> {
    // TODO(terminate-task): implement
    let _ = handle;
    todo!("termination_outcome")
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
    fn every_stop_cause_has_its_own_label() {
        // Then the label tells the causes apart
        assert_eq!(
            [
                StopCause::Terminate.label(),
                StopCause::Close.label(),
                StopCause::Delete.label(),
                StopCause::ProjectDelete.label(),
            ],
            ["terminate", "close", "delete", "project_delete"]
        );
    }
}
