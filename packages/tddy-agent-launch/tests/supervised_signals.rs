//! Acceptance tests for supervised signal delivery and EPERM liveness handling (A4):
//! - Supervised PTY mains route signals through `tddy-supervisor` (`SignalSession` / `StopSession`)
//!   without falling back to in-process `libc::kill`.
//! - Cross-user tmux pane processes route `SIGTERM`/`SIGKILL` through `OsUserShell` (`kill -s ...`)
//!   with start-time PID-reuse protection.
//! - `kill(pid, 0)` returning `EPERM` is treated as alive, never as "not alive".

use std::sync::Mutex;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::supervised_signal::{
    deliver_supervised_signal_with, signal_user_process_if_still_via_shell,
    signal_user_process_via_shell, SupervisedSignalClient,
};
use tddy_cli_sessions::process_start::{process_start, ProcessStart};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};
use tddy_rpc::Code;
use tddy_spawn::supervisor_client::SupervisedSignalOutcome;

struct RecordingSupervisor {
    calls: Mutex<Vec<(u32, i32)>>,
    outcome: Result<SupervisedSignalOutcome, String>,
}

impl RecordingSupervisor {
    fn answering(outcome: Result<SupervisedSignalOutcome, String>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            outcome,
        }
    }

    fn calls(&self) -> Vec<(u32, i32)> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl SupervisedSignalClient for RecordingSupervisor {
    async fn signal_session(
        &self,
        pid: u32,
        signal: i32,
    ) -> Result<SupervisedSignalOutcome, String> {
        self.calls.lock().unwrap().push((pid, signal));
        self.outcome.clone()
    }
}

#[tokio::test]
async fn supervised_signal_delivers_through_supervisor_when_running() {
    // Given a supervisor holding a running session pid
    let supervisor = RecordingSupervisor::answering(Ok(SupervisedSignalOutcome::Delivered));

    // When delivering SIGINT through the supervisor seam
    let msg = deliver_supervised_signal_with(&supervisor, 4242, "sess-1", libc::SIGINT)
        .await
        .expect("signal to running supervised session must succeed");

    // Then the supervisor received (4242, SIGINT) and the answer names the pid
    assert_eq!(supervisor.calls(), vec![(4242, libc::SIGINT)]);
    assert!(msg.contains("4242"), "message should name pid: {msg}");
}

#[tokio::test]
async fn supervised_signal_reports_exited_session_as_failed_precondition() {
    // Given a supervisor reporting the session has already exited
    let supervisor = RecordingSupervisor::answering(Ok(SupervisedSignalOutcome::AlreadyExited));

    // When delivering SIGTERM
    let status = deliver_supervised_signal_with(&supervisor, 4242, "sess-1", libc::SIGTERM)
        .await
        .expect_err("exited supervised session must fail precondition");

    // Then it reports FailedPrecondition ("process is not alive")
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert_eq!(supervisor.calls(), vec![(4242, libc::SIGTERM)]);
}

#[tokio::test]
async fn supervised_signal_fails_closed_when_supervisor_errors() {
    // Given an unreachable supervisor
    let supervisor =
        RecordingSupervisor::answering(Err("supervisor socket unreachable".to_string()));

    // When delivering SIGTERM
    let status = deliver_supervised_signal_with(&supervisor, 4242, "sess-1", libc::SIGTERM)
        .await
        .expect_err("supervisor error must fail closed");

    // Then it returns Internal naming the error (never silently falling back to libc::kill)
    assert_eq!(status.code(), Code::Internal);
    assert!(
        status.message().contains("supervisor socket unreachable"),
        "unexpected error: {}",
        status.message()
    );
}

#[tokio::test]
async fn signal_user_process_via_shell_runs_kill_as_session_user() {
    // Given an OsUserShell fake answering `kill` with exit 0
    let shell = InMemoryShell::new("os-user:dev");
    shell.answers_when(|_| Some(ExecOutput::succeeded(Vec::new())));

    // When sending SIGTERM and SIGKILL to a cross-user tmux pane pid
    let term_ok = signal_user_process_via_shell(&shell, 9876, libc::SIGTERM).await;
    let kill_ok = signal_user_process_via_shell(&shell, 9876, libc::SIGKILL).await;

    // Then both ran through the user's shell with explicit POSIX signal names
    assert!(term_ok);
    assert!(kill_ok);
    assert_eq!(
        shell.commands_run(),
        vec![
            "kill -s TERM 9876".to_string(),
            "kill -s KILL 9876".to_string(),
        ]
    );
}

#[tokio::test]
async fn signal_user_process_if_still_via_shell_skips_reissued_pid() {
    // Given the current test process pid paired with a stale start time (simulating PID reuse)
    let pid = std::process::id();
    let real_start = process_start(pid).expect("current process has a start time");
    let stale_start = ProcessStart::from_epoch_secs(1);
    assert_ne!(real_start, stale_start);

    let shell = InMemoryShell::new("os-user:dev");
    shell.answers_when(|_| Some(ExecOutput::succeeded(Vec::new())));

    // When signalling with the stale start time
    let sent =
        signal_user_process_if_still_via_shell(&shell, pid, stale_start, libc::SIGTERM).await;

    // Then no kill command is issued through the user shell
    assert!(!sent);
    assert_eq!(shell.commands_run(), Vec::<String>::new());

    // And when signalling with the matching start time, the kill command IS issued through the shell
    let sent_matching =
        signal_user_process_if_still_via_shell(&shell, pid, real_start, libc::SIGTERM).await;
    assert!(sent_matching);
    assert_eq!(shell.commands_run(), vec![format!("kill -s TERM {pid}")]);
}
