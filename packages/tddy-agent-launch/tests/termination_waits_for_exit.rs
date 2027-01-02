//! A stop answers only once what it killed is gone: the agent, the other processes of a group the
//! kill reaches, or a tool session's process tab. A SIGKILL returns before its target has exited,
//! and a zombie — exited, not yet reaped — counts as gone.
//!
//! The kill that lands late is a supervised agent's: its SIGKILL is the supervisor's to deliver,
//! and no supervisor listens at the socket these targets name, so the test delivers it, when it
//! chooses. A process tab ends when its holder reports so, which is the test's to do too.

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_agent_launch::stop_target::{ProcessRole, StopTarget};
use tddy_agent_launch::terminate_capture::CaptureStep;
use tddy_agent_launch::terminate_task::{
    spawn_termination, termination_outcome, StopCause, TerminateAgent, TerminationOutcome,
};
use tddy_cli_sessions::cli_session_manager::{CliSessionManager, ProcessTabHolder};
use tddy_cli_sessions::process_start::process_start;
use tddy_process_capture_api::api::{AgentCapturer, CaptureReport, CaptureRequest};
use tddy_task_api::api::{exit_channel, ChildExit, TaskHandle, Tasks};
use tddy_task_contract::MemTasks;
use tokio::sync::Notify;

/// The grace every stop here gives: it runs out at once.
const GRACE: Duration = Duration::from_millis(100);

/// How long a stop is watched not to answer while what it killed is still running. Far inside the
/// bound the stop itself waits, so only a stop that does not wait answers within it.
const STILL_RUNNING_FOR: Duration = Duration::from_millis(500);

/// A stand-in agent leading its own process group, as every PTY child does, that ignores SIGTERM.
/// Its whole group is killed when it drops.
struct Agent {
    leader: Child,
    member: Option<u32>,
}

impl Drop for Agent {
    fn drop(&mut self) {
        // SAFETY: the leader is unreaped until the `wait` below, so its group id is still its own.
        unsafe {
            libc::killpg(self.leader.id() as libc::pid_t, libc::SIGKILL);
        }
        let _ = self.leader.wait();
    }
}

impl Agent {
    fn running(script: &str) -> (Self, String) {
        let mut leader = Command::new("sh")
            .arg("-c")
            .arg(script)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn the stand-in agent");
        let mut said = String::new();
        BufReader::new(leader.stdout.take().unwrap())
            .read_line(&mut said)
            .expect("the agent says it is ready");
        (
            Self {
                leader,
                member: None,
            },
            said.trim().to_string(),
        )
    }

    fn alone() -> Self {
        Self::running("trap '' TERM; echo ready; exec cat").0
    }

    /// An agent with a second process in its group, which outlives the agent.
    fn with_a_process_in_its_group() -> Self {
        let (mut agent, member) =
            Self::running("trap '' TERM; sleep 60 >/dev/null & echo $!; exec cat");
        agent.member = Some(member.parse().expect("the member's pid"));
        agent
    }

    /// The SIGKILL lands on the agent alone. It is left unreaped: a zombie.
    fn dies(&self) {
        deliver_sigkill(self.leader.id());
    }

    fn its_group_member_dies(&self) {
        deliver_sigkill(self.member.expect("a group member"));
    }

    /// A supervised agent whose supervisor cannot be reached, so no stop's signal lands on it.
    fn target(&self) -> StopTarget {
        let pid = self.leader.id();
        StopTarget::Process {
            pid,
            start: process_start(pid).expect("the agent has a start"),
            role: ProcessRole::SupervisedPtyMain {
                socket_path: PathBuf::from("/nonexistent/supervisor.sock"),
            },
        }
    }
}

fn deliver_sigkill(pid: u32) {
    // SAFETY: a pid of the test's own stand-in agent, not reaped by the test.
    let sent = unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
    assert_eq!(sent, 0, "SIGKILL of {pid}");
}

fn a_session_manager() -> Arc<CliSessionManager> {
    Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    )
}

async fn a_stop_of(
    registry: &MemTasks,
    target: StopTarget,
    grace: Duration,
    cli: Arc<CliSessionManager>,
    capture: Option<CaptureStep>,
) -> Arc<TaskHandle> {
    spawn_termination(
        registry,
        "s-1",
        StopCause::Terminate,
        TerminateAgent {
            fs: tddy_fs_testing::disk_fs(),
            target,
            grace,
            cli,
            session_id: "s-1".to_string(),
            capture,
        },
    )
    .await
}

fn log_of(task: &TaskHandle) -> Vec<String> {
    task.log()
        .expect("a line log")
        .tail(50)
        .lines
        .into_iter()
        .map(|line| line.text)
        .collect()
}

/// Wait until `task`'s line log says `what`.
async fn the_log_says(task: &TaskHandle, what: &str) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !log_of(task).iter().any(|line| line.contains(what)) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the log never said {what:?}: {:?}", log_of(task)));
}

async fn has_not_answered(task: &TaskHandle) {
    let answered = tokio::time::timeout(STILL_RUNNING_FOR, termination_outcome(task)).await;
    assert!(
        answered.is_err(),
        "the stop answered {answered:?} while what it killed was still running"
    );
}

async fn answers(task: &TaskHandle) -> TerminationOutcome {
    tokio::time::timeout(Duration::from_secs(10), termination_outcome(task))
        .await
        .expect("the stop answers")
        .expect("an outcome")
}

fn killed_after_grace() -> TerminationOutcome {
    TerminationOutcome::KilledAfterGrace {
        grace: GRACE,
        capture: None,
    }
}

#[tokio::test]
async fn a_stop_answers_only_once_the_agent_it_killed_after_the_grace_is_gone() {
    // Given a stop of an agent whose SIGKILL has not landed yet
    let agent = Agent::alone();
    let registry = MemTasks::new();
    let task = a_stop_of(&registry, agent.target(), GRACE, a_session_manager(), None).await;
    the_log_says(&task, "ran out; SIGKILL now").await;

    // Then it does not answer while the agent runs
    has_not_answered(&task).await;

    // When the SIGKILL lands, leaving the agent a zombie
    agent.dies();

    // Then the stop answers
    assert_eq!(answers(&task).await, killed_after_grace());
}

#[tokio::test]
async fn a_cancelled_stop_answers_only_once_the_agent_it_killed_is_gone() {
    // Given a stop, cancelled, of an agent whose SIGKILL has not landed yet
    let agent = Agent::alone();
    let registry = MemTasks::new();
    let grace = Duration::from_secs(60);
    let task = a_stop_of(&registry, agent.target(), grace, a_session_manager(), None).await;
    the_log_says(&task, "waiting out").await;
    assert!(registry.cancel_task(&task.id).await);
    the_log_says(&task, "cancelled; SIGKILL now").await;

    // Then it does not answer while the agent runs
    has_not_answered(&task).await;

    // When the SIGKILL lands
    agent.dies();

    // Then the stop answers
    assert_eq!(answers(&task).await, TerminationOutcome::KilledOnCancel);
}

/// A capture that starts and never finishes.
struct ACaptureThatNeverEnds {
    started: Arc<Notify>,
}

#[async_trait]
impl AgentCapturer for ACaptureThatNeverEnds {
    async fn capture(&self, _request: CaptureRequest) -> std::io::Result<CaptureReport> {
        self.started.notify_one();
        std::future::pending().await
    }
}

#[tokio::test]
async fn a_stop_cancelled_during_its_capture_answers_only_once_the_agent_is_gone() {
    // Given a stop, cancelled while it captures, of an agent whose SIGKILL has not landed yet
    let agent = Agent::alone();
    let started = Arc::new(Notify::new());
    let registry = MemTasks::new();
    let task = a_stop_of(
        &registry,
        agent.target(),
        GRACE,
        a_session_manager(),
        Some(CaptureStep {
            capturer: Arc::new(ACaptureThatNeverEnds {
                started: Arc::clone(&started),
            }),
            into: PathBuf::from("/nonexistent/freeze-captures"),
            budget: Duration::from_secs(60),
            announce: None,
        }),
    )
    .await;
    tokio::time::timeout(Duration::from_secs(10), started.notified())
        .await
        .expect("the capture started");
    assert!(registry.cancel_task(&task.id).await);
    the_log_says(&task, "capture abandoned").await;

    // Then it does not answer while the agent runs
    has_not_answered(&task).await;

    // When the SIGKILL lands
    agent.dies();

    // Then the stop answers
    assert_eq!(answers(&task).await, TerminationOutcome::KilledOnCancel);
}

#[tokio::test]
async fn a_stop_answers_only_once_every_process_of_the_group_it_killed_is_gone() {
    // Given a stop of an agent leading a group with a second process in it
    let agent = Agent::with_a_process_in_its_group();
    let registry = MemTasks::new();
    let task = a_stop_of(&registry, agent.target(), GRACE, a_session_manager(), None).await;
    the_log_says(&task, "ran out; SIGKILL now").await;

    // When the SIGKILL lands on the agent alone
    agent.dies();

    // Then it does not answer while the other process runs
    has_not_answered(&task).await;

    // When that process dies too
    agent.its_group_member_dies();

    // Then the stop answers
    assert_eq!(answers(&task).await, killed_after_grace());
}

#[tokio::test]
async fn a_stop_whose_kill_never_lands_answers_after_its_bound_and_says_what_still_runs() {
    // Given a stop of an agent no SIGKILL ever reaches
    let agent = Agent::alone();
    let pid = agent.leader.id();
    let registry = MemTasks::new();
    let task = a_stop_of(&registry, agent.target(), GRACE, a_session_manager(), None).await;

    // When the stop runs its course
    let outcome = answers(&task).await;

    // Then it answers all the same, and its log says the agent is still running
    assert_eq!(outcome, killed_after_grace());
    let still_running = format!("s-1: agent {pid} still running 5s after SIGKILL");
    assert!(
        log_of(&task).contains(&still_running),
        "{:?}",
        log_of(&task)
    );
}

/// A holder that takes every signal and reports the child's end only when the test does.
struct AHolderThatOnlyListens;

#[async_trait]
impl ProcessTabHolder for AHolderThatOnlyListens {
    async fn stop(&self) -> anyhow::Result<()> {
        Ok(())
    }

    async fn signal(&self, _signal: i32) -> anyhow::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_stop_of_a_process_tab_answers_only_once_its_holder_reports_the_childs_end() {
    // Given a stop of a tool session's process tab, whose child has not ended
    let cli = a_session_manager();
    let (child_end, exit) = exit_channel();
    cli.register_process_tab(
        "s-1",
        "tddy-coder",
        4_000_000,
        exit,
        Arc::new(AHolderThatOnlyListens),
    )
    .await
    .expect("the process tab is registered");
    let registry = MemTasks::new();
    let target = StopTarget::ProcessTab {
        session_id: "s-1".to_string(),
    };
    let task = a_stop_of(&registry, target, GRACE, Arc::clone(&cli), None).await;
    the_log_says(&task, "SIGKILL its process tab").await;

    // Then it does not answer while the tab is held
    has_not_answered(&task).await;

    // When the holder reports the child's end
    child_end.send(ChildExit::with_code(0));

    // Then the stop answers
    assert_eq!(answers(&task).await, killed_after_grace());
}
