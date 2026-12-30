//! The end of a stop's kill: the stop waits until what its SIGKILL reaches is gone before it
//! answers, so "killed" is never said of a process that still runs. A SIGKILL returns before its
//! target has exited. A zombie is gone — nothing of it runs, and it may never be reaped by us.

use std::time::Duration;

use tddy_cli_sessions::process_start::{group_has_live_member, live_process_start};
use tddy_daemon_kernel::config::STOP_ANSWER_SLACK;
use tddy_task_api::api::TaskContext;
use tddy_task_handle::task_log::LogStream;

use super::{TerminateAgent, POLL};
use crate::stop_target::{group_to_kill, ProcessRole, StopTarget};

/// How long a stop waits, after its kill, for what it killed to be gone: half the slack a stop's
/// answer has over its grace and capture, the rest being the answer's trip. A process in
/// uninterruptible sleep can outlive its SIGKILL by longer than any bound, so there is one.
const KILL_CONFIRM_BUDGET: Duration = Duration::from_secs(STOP_ANSWER_SLACK.as_secs() / 2);

impl TerminateAgent {
    /// [`kill_now`](Self::kill_now), then wait for what it reaches to be gone. What still runs
    /// after [`KILL_CONFIRM_BUDGET`] is named on the task's line log and in a warning.
    pub(super) async fn kill_and_await_exit(&self, ctx: &TaskContext) {
        // Read before the kill: an agent that is gone no longer says which group it led.
        let group = self.group_reached_by_the_kill();
        self.kill_now(ctx).await;
        let deadline = tokio::time::Instant::now() + KILL_CONFIRM_BUDGET;
        while let Some(survivor) = self.survivor_of_the_kill(group).await {
            if tokio::time::Instant::now() >= deadline {
                let line = format!(
                    "{}: {survivor} still running {}s after SIGKILL",
                    self.session_id,
                    KILL_CONFIRM_BUDGET.as_secs()
                );
                if let Some(log) = ctx.log() {
                    log.append(LogStream::Info, &line);
                }
                log::warn!(target: "tddy_daemon::terminate_session", "{line}");
                return;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// The process group the kill reaches besides the agent's pid: the one the agent leads. An
    /// in-process kill signals it, and the supervisor's `StopSession` does for an agent it
    /// spawned. A tmux pane's kill reaches its pid alone.
    fn group_reached_by_the_kill(&self) -> Option<i32> {
        let StopTarget::Process { pid, role, .. } = &self.target else {
            return None;
        };
        if matches!(role, ProcessRole::TmuxPane { .. }) {
            return None;
        }
        // SAFETY: `getpgid` takes a plain pid and only reads the process table.
        let (daemon_pgid, agent_pgid) =
            unsafe { (libc::getpgid(0), libc::getpgid(*pid as libc::pid_t)) };
        (agent_pgid > 0)
            .then(|| group_to_kill(*pid, agent_pgid, daemon_pgid))
            .flatten()
    }

    /// What the kill reaches that still runs, named for the line log; `None` once all is gone. The
    /// agent is its pid with its recorded start, so a reissued pid is not mistaken for it.
    async fn survivor_of_the_kill(&self, group: Option<i32>) -> Option<String> {
        match &self.target {
            StopTarget::Process { pid, start, .. } => {
                if live_process_start(*pid) == Some(*start) {
                    return Some(format!("agent {pid}"));
                }
                group
                    .filter(|&pgid| group_has_live_member(pgid))
                    .map(|pgid| format!("a process of group {pgid}"))
            }
            // The tab is held until its holder reports the child's end.
            StopTarget::ProcessTab { .. } => self
                .target
                .is_running(&self.cli)
                .await
                .then(|| "its process tab".to_string()),
        }
    }
}
