//! The one line the daemon logs when a session's `main` terminal ends.

use std::time::{Duration, Instant};

use tddy_task_api::api::TaskStatus;

/// A spawned `main` terminal's pid and start, held until it ends so its exit can be logged with
/// its lifetime.
pub(crate) struct MainExitWatch {
    pid: u32,
    started: Instant,
}

impl MainExitWatch {
    pub(crate) fn new(pid: u32) -> Self {
        Self {
            pid,
            started: Instant::now(),
        }
    }

    /// The log line for this terminal's end under `status`.
    pub(crate) fn describe(&self, session_id: &str, status: &TaskStatus) -> String {
        describe_main_exit(session_id, self.pid, status, self.started.elapsed())
    }
}

/// Describe the end of `session_id`'s `main` terminal: its pid, how it ended and how long it ran.
/// An agent that dies unseen is otherwise indistinguishable from one still running.
pub(crate) fn describe_main_exit(
    session_id: &str,
    pid: u32,
    status: &TaskStatus,
    ran: Duration,
) -> String {
    format!(
        "main exited: session={session_id} pid={pid} outcome={} ran={:.1}s",
        outcome_of(status),
        ran.as_secs_f64()
    )
}

/// Log `session_id`'s ended `main` under `status`: a failure or a non-zero exit at `warn`, any
/// other end at `info` — unless the daemon was stopping that main, which is a stop whatever the
/// exit status.
pub(crate) fn log_main_exit(
    session_id: &str,
    watch: &MainExitWatch,
    status: &TaskStatus,
    stopped_by_daemon: bool,
) {
    let line = watch.describe(session_id, status);
    if exit_is_a_failure(status, stopped_by_daemon) {
        log::warn!(target: "tddy_daemon::claude_cli_session", "{line}");
    } else {
        log::info!(target: "tddy_daemon::claude_cli_session", "{line}");
    }
}

/// The exit code an ended terminal's status carries, when one was seen: a completed task's
/// code. A failure, a stop and a still-running task have none.
pub(crate) fn exit_code_of(status: &TaskStatus) -> Option<i32> {
    match status {
        TaskStatus::Completed { exit_code } => *exit_code,
        _ => None,
    }
}

/// How an ended terminal's status reads (`exit code 3`, the failure itself).
pub(crate) fn outcome_of(status: &TaskStatus) -> String {
    match status {
        TaskStatus::Completed {
            exit_code: Some(code),
        } => format!("exit code {code}"),
        TaskStatus::Completed { exit_code: None } => "exit code unknown".to_string(),
        TaskStatus::Failed { message } => message.clone(),
        TaskStatus::Cancelled => "stopped by the daemon".to_string(),
        TaskStatus::Pending | TaskStatus::Running => "still running".to_string(),
    }
}

/// Whether an ended main's exit is a failure, logged at `warn`: a failed task or a non-zero exit —
/// unless the daemon was stopping that main (`#hard-stop` 1/5). A stopped main's exit status is
/// whatever its process answers the signal with: a direct `coder ssh` client exits 1 on SIGTERM, and
/// that is a stop, not a failure (`docs/dev/todo/2026-11-22-coder-target-stop-reads-exit-code-1.md`).
pub(crate) fn exit_is_a_failure(status: &TaskStatus, stopped_by_daemon: bool) -> bool {
    if stopped_by_daemon {
        return false;
    }
    match status {
        TaskStatus::Failed { .. } => true,
        TaskStatus::Completed { exit_code } => exit_code.is_some_and(|code| code != 0),
        _ => false,
    }
}

impl super::CliSessionManager {
    /// Record that the daemon is ending `session_id`'s main (a termination task is about to signal
    /// it), so the main's exit is logged and announced as stopped by the daemon whatever its exit
    /// status (`#hard-stop` 1/5).
    pub async fn mark_main_stopping(&self, session_id: &str) {
        self.mains_stopping
            .write()
            .await
            .insert(session_id.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_main_the_daemon_was_stopping_is_not_a_failure_whatever_its_exit_status() {
        // Given a direct coder client that answered the daemon's SIGTERM with exit 1
        let status = TaskStatus::Completed { exit_code: Some(1) };

        // Then its end is a stop, not a failure
        assert!(!exit_is_a_failure(&status, true));
    }

    #[test]
    fn a_main_that_exits_non_zero_on_its_own_is_still_a_failure() {
        // Given a main nobody stopped that exited 1
        let status = TaskStatus::Completed { exit_code: Some(1) };

        // Then it is a failure
        assert!(exit_is_a_failure(&status, false));
    }

    #[test]
    fn an_ended_main_is_described_with_its_outcome_and_lifetime() {
        // Given a main that exited with code 3 after 1.3 s
        let status = TaskStatus::Completed { exit_code: Some(3) };

        // When its end is described
        let line = describe_main_exit("01a1de51", 96609, &status, Duration::from_millis(1300));

        // Then the line names the session, the pid, the outcome and the lifetime
        assert_eq!(
            line,
            "main exited: session=01a1de51 pid=96609 outcome=exit code 3 ran=1.3s"
        );
    }

    #[test]
    fn a_signalled_main_names_the_signal() {
        // Given a main the kernel terminated
        let status = TaskStatus::Failed {
            message: "terminated by signal Killed".to_string(),
        };

        // When its end is described
        let line = describe_main_exit("s1", 7, &status, Duration::from_secs(40));

        // Then the outcome is the failure as reported
        assert_eq!(
            line,
            "main exited: session=s1 pid=7 outcome=terminated by signal Killed ran=40.0s"
        );
    }

    #[test]
    fn a_cancelled_main_says_the_daemon_stopped_it() {
        // Given a main the daemon cancelled
        let status = TaskStatus::Cancelled;

        // When its end is described
        let line = describe_main_exit("s1", 7, &status, Duration::from_secs(2));

        // Then the outcome says the daemon stopped it
        assert_eq!(
            line,
            "main exited: session=s1 pid=7 outcome=stopped by the daemon ran=2.0s"
        );
    }
}
