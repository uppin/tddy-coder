//! A termination captures an agent still running when its grace runs out, before the SIGKILL —
//! within the capture's budget, and never past a cancel (`#hard-stop` 2/5).
//!
//! The agent is a real process that ignores SIGTERM; the capturer is one the test controls, so the
//! capture's own timing is the test's to decide.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_agent_launch::stop_target::{ProcessRole, StopTarget};
use tddy_agent_launch::terminate_capture::CaptureStep;
use tddy_agent_launch::terminate_task::{
    spawn_termination, termination_outcome, StopCause, TerminateAgent, TerminationOutcome,
};
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_cli_sessions::process_start::process_start;
use tddy_process_capture_api::api::{AgentCapturer, CaptureReport, CaptureRequest};
use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Notify;

/// An agent that ignores SIGTERM, held open on the test's stdin pipe; ready once it says so.
async fn an_agent_that_ignores_sigterm() -> (Child, u32) {
    let mut child = Command::new("sh")
        .arg("-c")
        .arg("trap '' TERM; echo ready; exec cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn the stand-in agent");
    let pid = child.id().expect("a pid");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .await
        .expect("the agent says it is ready");
    assert_eq!(line.trim(), "ready");
    (child, pid)
}

/// A capture that starts and never finishes: it says when it has started.
struct ACaptureThatNeverEnds {
    started: Arc<Notify>,
}

#[async_trait]
impl AgentCapturer for ACaptureThatNeverEnds {
    async fn capture(&self, _request: CaptureRequest) -> io::Result<CaptureReport> {
        self.started.notify_one();
        std::future::pending().await
    }
}

fn a_termination_of(pid: u32, grace: Duration, capture: CaptureStep) -> TerminateAgent {
    TerminateAgent {
        fs: tddy_fs_testing::disk_fs(),
        target: StopTarget::Process {
            pid,
            start: process_start(pid).expect("the agent has a start"),
            role: ProcessRole::PtyMain,
        },
        grace,
        cli: Arc::new(
            CliSessionManager::new(tddy_fs_testing::disk_fs())
                .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
        ),
        session_id: "s-1".to_string(),
        capture: Some(capture),
    }
}

async fn is_reaped_soon(agent: &mut Child) -> bool {
    tokio::time::timeout(Duration::from_secs(5), agent.wait())
        .await
        .is_ok()
}

#[tokio::test]
async fn cancelling_a_termination_task_during_its_capture_kills_the_agent_at_once() {
    // Given an agent that ignores SIGTERM, being terminated with a short grace and a capture that
    // never finishes, under a budget of a minute
    let (mut agent, pid) = an_agent_that_ignores_sigterm().await;
    let started = Arc::new(Notify::new());
    let registry = MemTasks::new();
    let task = spawn_termination(
        &registry,
        "s-1",
        StopCause::Terminate,
        a_termination_of(
            pid,
            Duration::from_millis(200),
            CaptureStep {
                capturer: Arc::new(ACaptureThatNeverEnds {
                    started: Arc::clone(&started),
                }),
                into: PathBuf::from("/nonexistent/freeze-captures"),
                budget: Duration::from_secs(60),
                announce: None,
            },
        ),
    )
    .await;
    tokio::time::timeout(Duration::from_secs(10), started.notified())
        .await
        .expect("the grace ran out and the capture started");

    // When the task is cancelled mid-capture
    assert!(registry.cancel_task(&task.id).await);

    // Then the agent is killed at once, the capture abandoned, and the log says so
    let outcome = tokio::time::timeout(Duration::from_secs(5), termination_outcome(&task))
        .await
        .expect("the task ends at once")
        .expect("an outcome");
    assert_eq!(outcome, TerminationOutcome::KilledOnCancel);
    assert!(
        is_reaped_soon(&mut agent).await,
        "the agent outlived the cancel"
    );
    let log: Vec<String> = task
        .log()
        .expect("a line log")
        .tail(50)
        .lines
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert!(
        log.iter().any(|l| l.contains("capture abandoned")),
        "{log:?}"
    );
}

#[tokio::test]
async fn a_capture_that_outlasts_its_budget_is_abandoned_and_the_agent_killed_anyway() {
    // Given an agent that ignores SIGTERM, a capture that never finishes and a budget of half a
    // second
    let (mut agent, pid) = an_agent_that_ignores_sigterm().await;
    let registry = MemTasks::new();
    let task = spawn_termination(
        &registry,
        "s-1",
        StopCause::Terminate,
        a_termination_of(
            pid,
            Duration::from_millis(200),
            CaptureStep {
                capturer: Arc::new(ACaptureThatNeverEnds {
                    started: Arc::new(Notify::new()),
                }),
                into: PathBuf::from("/nonexistent/freeze-captures"),
                budget: Duration::from_millis(500),
                announce: None,
            },
        ),
    )
    .await;

    // When the termination runs its course
    let outcome = tokio::time::timeout(Duration::from_secs(10), termination_outcome(&task))
        .await
        .expect("the budget bounds the capture")
        .expect("an outcome");

    // Then the agent was killed after its grace, with no capture to show
    assert_eq!(
        outcome,
        TerminationOutcome::KilledAfterGrace {
            grace: Duration::from_millis(200),
            capture: None,
        }
    );
    assert!(
        is_reaped_soon(&mut agent).await,
        "the agent outlived the budget"
    );
}
