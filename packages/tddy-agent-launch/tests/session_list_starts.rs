//! A session's start as the session list shows it (`#start-tab` 3/8): its kept start task read as
//! an entry — the task's labels, its state, its log's last line, and what its end line says.
//!
//! The tasks are tasks of the `Tasks` fake, spawned as a start spawns its own (kind, labels,
//! kept, with a log) with a body that writes the lines it is given and ends when the test says so.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-list-starts.md

use std::collections::BTreeMap;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_agent_launch::session_list_starts::{
    start_entry_of, starts_still_becoming_sessions, RegistryStartLister, StartLister,
    START_TASK_KIND,
};
use tddy_agent_launch::start_task_log::{
    START_END_TAG, START_LABEL_AGENT, START_LABEL_DISPLAY_NAME, START_LABEL_OS_USER,
    START_LABEL_PROJECT_ID, START_LABEL_SESSION_TYPE, START_STEP_TAG,
};
use tddy_service_interface::proto::session::{SessionEntry, SessionStartEntry, SessionStartState};
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskHandle, TaskLabels, TaskSpec, TaskStatus, Tasks,
};
use tddy_task_contract::MemTasks;
use tddy_task_handle::task_log::{LogStream, LogTag};
use tokio::sync::Notify;

const THIS_HOST: &str = "mac-studio";
const ADA: &str = "ada";

/// A line a start's log holds: its text and its tag.
struct ALine {
    text: &'static str,
    tag: LogTag,
}

fn a_step_line(text: &'static str, step: &str) -> ALine {
    ALine {
        text,
        tag: LogTag {
            kind: START_STEP_TAG.to_string(),
            attributes: BTreeMap::from([
                ("step".to_string(), step.to_string()),
                ("boundary".to_string(), "begin".to_string()),
            ]),
        },
    }
}

fn an_end_line(text: &'static str, attributes: &[(&str, &str)]) -> ALine {
    ALine {
        text,
        tag: LogTag {
            kind: START_END_TAG.to_string(),
            attributes: attributes
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        },
    }
}

/// How a start's body ends once released.
#[derive(Clone)]
enum Ends {
    Succeeded { session_id: &'static str },
    Failed { message: &'static str },
}

/// A start's body: writes its lines, then waits to be released, then writes its end lines and ends
/// as told.
struct AStartBody {
    lines: Vec<ALine>,
    end_lines: Vec<ALine>,
    ends: Ends,
    release: Arc<Notify>,
}

#[async_trait::async_trait]
impl TaskBody for AStartBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let log = ctx.log().expect("a start task has a log");
        for line in self.lines {
            log.append_tagged(LogStream::Stdout, line.text, line.tag);
        }
        self.release.notified().await;
        for line in self.end_lines {
            log.append_tagged(LogStream::Stdout, line.text, line.tag);
        }
        match self.ends {
            Ends::Succeeded { session_id } => {
                ctx.set_result(format!("{{\"session_id\":\"{session_id}\"}}"));
                TaskStatus::Completed { exit_code: Some(0) }
            }
            Ends::Failed { message } => TaskStatus::Failed {
                message: message.to_string(),
            },
        }
    }
}

/// The labels a start of `os_user`'s `widgets` project, starting a `claude` session, carries.
fn a_starts_labels(os_user: &str) -> TaskLabels {
    TaskLabels(BTreeMap::from([
        (START_LABEL_OS_USER.to_string(), os_user.to_string()),
        (START_LABEL_PROJECT_ID.to_string(), "widgets".to_string()),
        (
            START_LABEL_SESSION_TYPE.to_string(),
            "claude-cli".to_string(),
        ),
        (START_LABEL_AGENT.to_string(), "claude".to_string()),
        (
            START_LABEL_DISPLAY_NAME.to_string(),
            "Fix the flaky test".to_string(),
        ),
    ]))
}

/// A start running in `registry`, and the hook that ends it.
struct ARunningStart {
    handle: Arc<TaskHandle>,
    release: Arc<Notify>,
}

impl ARunningStart {
    /// Ends the start and waits until its task says so.
    async fn ends(&self) {
        self.release.notify_one();
        let mut status = self.handle.status_watch();
        status
            .wait_for(TaskStatus::is_terminal)
            .await
            .expect("the start's task ends");
    }
}

async fn a_start_of(
    registry: &MemTasks,
    os_user: &str,
    lines: Vec<ALine>,
    end_lines: Vec<ALine>,
    ends: Ends,
) -> ARunningStart {
    let release = Arc::new(Notify::new());
    let line_count = lines.len() as u64;
    let handle = registry
        .spawn_with(
            Box::new(AStartBody {
                lines,
                end_lines,
                ends,
                release: Arc::clone(&release),
            }),
            TaskSpec {
                kind: START_TASK_KIND.to_string(),
                labels: a_starts_labels(os_user),
                retention: Retention::Kept,
                with_log: true,
                ..TaskSpec::default()
            },
        )
        .await;
    // The body has written its first lines before the test reads the entry.
    let log = handle.log().expect("a start task has a log");
    let mut lines_written = log.subscribe();
    while log.next_offset() < line_count {
        lines_written
            .recv()
            .await
            .expect("the start writes its lines");
    }
    ARunningStart { handle, release }
}

/// What an entry of `ada`'s start in `widgets` says, before its state and lines are known.
fn adas_entry(handle: &TaskHandle) -> SessionStartEntry {
    SessionStartEntry {
        task_id: handle.id.0.clone(),
        daemon_instance_id: THIS_HOST.to_string(),
        project_id: "widgets".to_string(),
        session_type: "claude-cli".to_string(),
        agent: "claude".to_string(),
        display_name: "Fix the flaky test".to_string(),
        started_unix_ms: handle.created_unix_ms,
        ..SessionStartEntry::default()
    }
}

#[tokio::test]
async fn a_start_task_becomes_an_entry_with_its_labels_state_and_latest_line() {
    // Given ada's running start, two steps in
    let registry = MemTasks::new();
    let start = a_start_of(
        &registry,
        ADA,
        vec![
            a_step_line("Resolving the project", "resolve_project"),
            a_step_line("Cloning repository", "clone"),
        ],
        vec![],
        Ends::Failed { message: "never" },
    )
    .await;

    // When
    let entry = start_entry_of(&start.handle, THIS_HOST);

    // Then
    assert_eq!(
        entry,
        SessionStartEntry {
            state: SessionStartState::SessionStartRunning as i32,
            latest_line: "Cloning repository".to_string(),
            ..adas_entry(&start.handle)
        }
    );
}

#[tokio::test]
async fn a_succeeded_start_carries_the_session_its_result_names() {
    // Given ada's start, which ends having created session s-9
    let registry = MemTasks::new();
    let start = a_start_of(
        &registry,
        ADA,
        vec![a_step_line("Starting the agent", "launch")],
        vec![an_end_line(
            "Session s-9 started",
            &[("state", "succeeded"), ("session_id", "s-9")],
        )],
        Ends::Succeeded { session_id: "s-9" },
    )
    .await;

    // When it ends
    start.ends().await;
    let entry = start_entry_of(&start.handle, THIS_HOST);

    // Then
    assert_eq!(
        (entry.finished_unix_ms > 0, entry.clone()),
        (
            true,
            SessionStartEntry {
                state: SessionStartState::SessionStartSucceeded as i32,
                latest_line: "Session s-9 started".to_string(),
                session_id: "s-9".to_string(),
                finished_unix_ms: entry.finished_unix_ms,
                ..adas_entry(&start.handle)
            }
        )
    );
}

#[tokio::test]
async fn a_failed_start_carries_its_error() {
    // Given ada's start, whose clone fails
    let registry = MemTasks::new();
    let start = a_start_of(
        &registry,
        ADA,
        vec![a_step_line("Cloning repository", "clone")],
        vec![an_end_line(
            "Start failed: repository not found",
            &[("state", "failed"), ("error", "repository not found")],
        )],
        Ends::Failed {
            message: "repository not found",
        },
    )
    .await;

    // When it ends
    start.ends().await;
    let entry = start_entry_of(&start.handle, THIS_HOST);

    // Then
    assert_eq!(
        (
            SessionStartState::try_from(entry.state),
            entry.error,
            entry.latest_line
        ),
        (
            Ok(SessionStartState::SessionStartFailed),
            "repository not found".to_string(),
            "Start failed: repository not found".to_string()
        )
    );
}

#[tokio::test]
async fn another_users_start_is_not_listed() {
    // Given a registry holding ada's start, bob's start, and a task of ada's that is not a start
    let registry = Arc::new(MemTasks::new());
    let adas = a_start_of(
        &registry,
        ADA,
        vec![a_step_line("Cloning repository", "clone")],
        vec![],
        Ends::Failed { message: "never" },
    )
    .await;
    let _bobs = a_start_of(
        &registry,
        "bob",
        vec![a_step_line("Cloning repository", "clone")],
        vec![],
        Ends::Failed { message: "never" },
    )
    .await;
    let _not_a_start = registry
        .spawn_with(
            Box::new(AStartBody {
                lines: vec![],
                end_lines: vec![],
                ends: Ends::Failed { message: "never" },
                release: Arc::new(Notify::new()),
            }),
            TaskSpec {
                kind: "shell".to_string(),
                labels: a_starts_labels(ADA),
                retention: Retention::Kept,
                with_log: true,
                ..TaskSpec::default()
            },
        )
        .await;

    // When ada's starts are listed
    let listed = RegistryStartLister {
        registry: registry.clone(),
        os_user: ADA.to_string(),
        daemon_instance_id: THIS_HOST.to_string(),
    }
    .list_starts()
    .await
    .expect("the registry's starts are listed");

    // Then only ada's start is
    assert_eq!(
        listed
            .iter()
            .map(|entry| entry.task_id.clone())
            .collect::<Vec<_>>(),
        vec![adas.handle.id.0.clone()]
    );
}

fn a_listed_start(task_id: &str, state: SessionStartState, session_id: &str) -> SessionStartEntry {
    SessionStartEntry {
        task_id: task_id.to_string(),
        daemon_instance_id: THIS_HOST.to_string(),
        state: state as i32,
        session_id: session_id.to_string(),
        ..SessionStartEntry::default()
    }
}

fn a_listed_session(session_id: &str) -> SessionEntry {
    SessionEntry {
        session_id: session_id.to_string(),
        daemon_instance_id: THIS_HOST.to_string(),
        ..SessionEntry::default()
    }
}

#[test]
fn a_succeeded_start_is_hidden_once_its_session_is_in_the_same_listing() {
    // Given a running start, a failed one, one that succeeded with a listed session, and one that
    // succeeded with a session not listed yet
    let starts = vec![
        a_listed_start("task-1", SessionStartState::SessionStartRunning, ""),
        a_listed_start("task-2", SessionStartState::SessionStartFailed, ""),
        a_listed_start("task-3", SessionStartState::SessionStartSucceeded, "s-3"),
        a_listed_start("task-4", SessionStartState::SessionStartSucceeded, "s-4"),
    ];

    // When
    let still = starts_still_becoming_sessions(starts, &[a_listed_session("s-3")]);

    // Then
    assert_eq!(
        still
            .iter()
            .map(|entry| entry.task_id.as_str())
            .collect::<Vec<_>>(),
        vec!["task-1", "task-2", "task-4"]
    );
}
