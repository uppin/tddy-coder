//! `TaskService` over a task's line log: `ReadTaskOutput` (tail / offset), `WatchTask` from an
//! offset, `GrepTaskOutput`, `ListTasks` filters, and the new `TaskInfo` fields.
//!
//! The handler is called in-process over the `Tasks` fake; no transport.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_daemon_sandbox::task_service::TaskServiceImpl;
use tddy_rpc::Request;
use tddy_service_interface::proto::tasks::{
    ChannelKindProto, GrepTaskOutputRequest, ListTasksRequest, LogStreamProto,
    ReadTaskOutputRequest, TaskService, TaskStatusProto, WatchTaskRequest,
};
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskHandle, TaskLabels, TaskSpec, TaskStatus, Tasks,
    LABEL_HOST,
};
use tddy_task_contract::MemTasks;
use tddy_task_handle::task_log::{LogStream, LogTag, MAX_READ_LINES};
use tokio_stream::StreamExt;

const TOKEN: &str = "good-token";
const WAIT: Duration = Duration::from_secs(30);
const DEVBOX: &str = "laptop/coder/acct/ada/devbox";

/// Writes `lines` (stdout, except those starting `!`, which go to stderr) and then completes, or —
/// with `then_wait` — keeps running until cancelled.
struct WritesLines {
    lines: Vec<&'static str>,
    then_wait: bool,
}

#[async_trait]
impl TaskBody for WritesLines {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let log = ctx.log().expect("spawned with a log");
        for line in self.lines {
            match line.strip_prefix('!') {
                Some(err) => log.append(LogStream::Stderr, err),
                None => log.append(LogStream::Stdout, line),
            };
        }
        if self.then_wait {
            ctx.cancel_token().cancelled().await;
            return TaskStatus::Cancelled;
        }
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

fn a_service(registry: &MemTasks) -> TaskServiceImpl {
    TaskServiceImpl::new(
        Arc::new(registry.clone()),
        Arc::new(|token: &str| (token == TOKEN).then(|| "ada".to_string())),
    )
}

fn a_host_task_spec(host: &str, session: &str) -> TaskSpec {
    let mut labels = TaskLabels::default();
    labels.0.insert(LABEL_HOST.to_string(), host.to_string());
    TaskSpec {
        kind: "host_start".to_string(),
        session_id: session.to_string(),
        labels,
        retention: Retention::Kept,
        with_log: true,
        ..Default::default()
    }
}

async fn a_finished_task(registry: &MemTasks, lines: Vec<&'static str>) -> Arc<TaskHandle> {
    let handle = registry
        .spawn_with(
            Box::new(WritesLines {
                lines,
                then_wait: false,
            }),
            a_host_task_spec(DEVBOX, "orchestrator-1"),
        )
        .await;
    let mut status = handle.status_watch();
    tokio::time::timeout(WAIT, async {
        while !status.borrow().is_terminal() {
            status.changed().await.expect("status channel open");
        }
    })
    .await
    .expect("the task ends");
    handle
}

#[tokio::test]
async fn read_task_output_with_tail_answers_the_last_lines_and_next_offset() {
    // Given
    let registry = MemTasks::new();
    let task = a_finished_task(&registry, vec!["one", "two", "three", "!four"]).await;

    // When
    let answer = a_service(&registry)
        .read_task_output(Request::direct(ReadTaskOutputRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            tail: 2,
            ..Default::default()
        }))
        .await
        .expect("ReadTaskOutput answers")
        .into_inner();

    // Then
    let lines: Vec<(u64, i32, &str)> = answer
        .lines
        .iter()
        .map(|l| (l.offset, l.stream, l.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        vec![
            (2, LogStreamProto::LogStreamStdout as i32, "three"),
            (3, LogStreamProto::LogStreamStderr as i32, "four"),
        ]
    );
    assert_eq!(answer.next_offset, 4);
    assert_eq!(
        answer.task.expect("the task's info").status,
        TaskStatusProto::TaskStatusCompleted as i32
    );
}

#[tokio::test]
async fn watch_task_from_an_offset_replays_from_it_then_follows_new_lines() {
    // Given — a running task with three lines
    let registry = MemTasks::new();
    let task = registry
        .spawn_with(
            Box::new(WritesLines {
                lines: vec!["a", "b", "c"],
                then_wait: true,
            }),
            a_host_task_spec(DEVBOX, "orchestrator-1"),
        )
        .await;
    let log = task.log().expect("spawned with a log");
    tokio::time::timeout(WAIT, async {
        while log.next_offset() < 3 {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the three lines are written");

    // When — watching from offset 1, then a new line is appended
    let mut stream = a_service(&registry)
        .watch_task(Request::direct(WatchTaskRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            channel_id: "log".to_string(),
            from_offset: Some(1),
            ..Default::default()
        }))
        .await
        .expect("WatchTask opens")
        .into_inner();
    let mut seen = Vec::new();
    for _ in 0..2 {
        let event = tokio::time::timeout(WAIT, stream.next())
            .await
            .expect("an event")
            .expect("open")
            .expect("ok");
        let line = event.log_line.expect("a log line event");
        seen.push((line.offset, line.text, event.is_replay));
    }
    log.append(LogStream::Stdout, "d");
    let live = tokio::time::timeout(WAIT, stream.next())
        .await
        .expect("an event")
        .expect("open")
        .expect("ok");

    // Then
    assert_eq!(
        seen,
        vec![(1, "b".to_string(), true), (2, "c".to_string(), true)]
    );
    let live_line = live.log_line.expect("a log line event");
    assert_eq!(
        (live_line.offset, live_line.text.as_str(), live.is_replay),
        (3, "d", false)
    );
    registry.cancel_task(&task.id).await;
}

#[tokio::test]
async fn watching_a_log_longer_than_the_read_limit_replays_every_line_it_holds() {
    // Given — a running task whose log holds one line past the published read limit
    let registry = MemTasks::new();
    let task = registry
        .spawn_with(
            Box::new(WritesLines {
                lines: vec![],
                then_wait: true,
            }),
            a_host_task_spec(DEVBOX, "orchestrator-1"),
        )
        .await;
    let log = task.log().expect("spawned with a log");
    for n in 0..(MAX_READ_LINES + 1) {
        log.append(LogStream::Stdout, &format!("line {n}"));
    }

    // When — watching from the start
    let mut stream = a_service(&registry)
        .watch_task(Request::direct(WatchTaskRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            channel_id: "log".to_string(),
            ..Default::default()
        }))
        .await
        .expect("WatchTask opens")
        .into_inner();
    let mut replayed = Vec::new();
    for n in 0..(MAX_READ_LINES + 1) {
        let event = tokio::time::timeout(WAIT, stream.next())
            .await
            .unwrap_or_else(|_| panic!("the replayed line {n} never arrived"))
            .expect("the stream stays open")
            .expect("the event is ok");
        let line = event.log_line.expect("a log line event");
        replayed.push((line.offset, event.is_replay));
    }

    // Then — every held line is replayed, in offset order, none skipped to the frontier
    assert_eq!(
        replayed,
        (0..(MAX_READ_LINES + 1))
            .map(|offset| (offset as u64, true))
            .collect::<Vec<_>>(),
        "the whole held log is replayed even past the read limit"
    );
    registry.cancel_task(&task.id).await;
}

#[tokio::test]
async fn grep_task_output_answers_matches_and_says_when_truncated() {
    // Given
    let registry = MemTasks::new();
    let task = a_finished_task(
        &registry,
        vec![
            "fetching",
            "!error: quota exceeded",
            "retrying",
            "!error: quota exceeded",
            "giving up",
        ],
    )
    .await;

    // When
    let answer = a_service(&registry)
        .grep_task_output(Request::direct(GrepTaskOutputRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            pattern: "quota".to_string(),
            context_lines: 1,
            max_matches: 1,
            ..Default::default()
        }))
        .await
        .expect("GrepTaskOutput answers")
        .into_inner();

    // Then
    assert_eq!(answer.matches.len(), 1);
    let first = &answer.matches[0];
    assert_eq!(first.line.as_ref().map(|l| l.offset), Some(1));
    assert_eq!(
        first
            .before
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["fetching"]
    );
    assert_eq!(
        first
            .after
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["retrying"]
    );
    assert!(answer.truncated);
}

#[tokio::test]
async fn grep_task_output_refuses_an_invalid_pattern_as_invalid_argument() {
    // Given
    let registry = MemTasks::new();
    let task = a_finished_task(&registry, vec!["x"]).await;

    // When
    let refused = a_service(&registry)
        .grep_task_output(Request::direct(GrepTaskOutputRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            pattern: "[".to_string(),
            max_matches: 10,
            ..Default::default()
        }))
        .await
        .expect_err("an invalid pattern is refused");

    // Then
    assert_eq!(refused.code, tddy_rpc::Code::InvalidArgument);
    assert!(
        refused.message.contains("invalid pattern"),
        "got {:?}",
        refused.message
    );
}

#[tokio::test]
async fn list_tasks_filters_by_host_label_and_state() {
    // Given — a finished task on the devbox, a running one on a VM
    let registry = MemTasks::new();
    let devbox = a_finished_task(&registry, vec!["started"]).await;
    let vm = registry
        .spawn_with(
            Box::new(WritesLines {
                lines: vec![],
                then_wait: true,
            }),
            a_host_task_spec("laptop/vm/build-box", "orchestrator-1"),
        )
        .await;

    // When
    let on_devbox = a_service(&registry)
        .list_tasks(Request::direct(ListTasksRequest {
            session_token: TOKEN.to_string(),
            host: DEVBOX.to_string(),
            ..Default::default()
        }))
        .await
        .expect("ListTasks answers")
        .into_inner();
    let running = a_service(&registry)
        .list_tasks(Request::direct(ListTasksRequest {
            session_token: TOKEN.to_string(),
            states: vec![TaskStatusProto::TaskStatusRunning as i32],
            ..Default::default()
        }))
        .await
        .expect("ListTasks answers")
        .into_inner();

    // Then
    assert_eq!(
        on_devbox
            .tasks
            .iter()
            .map(|t| t.task_id.clone())
            .collect::<Vec<_>>(),
        vec![devbox.id.0.clone()]
    );
    assert_eq!(
        running
            .tasks
            .iter()
            .map(|t| t.task_id.clone())
            .collect::<Vec<_>>(),
        vec![vm.id.0.clone()]
    );
    registry.cancel_task(&vm.id).await;
}

#[tokio::test]
async fn task_info_carries_session_labels_and_the_log_channel() {
    // Given
    let registry = MemTasks::new();
    let task = a_finished_task(&registry, vec!["one"]).await;

    // When
    let listed = a_service(&registry)
        .list_tasks(Request::direct(ListTasksRequest {
            session_token: TOKEN.to_string(),
            ..Default::default()
        }))
        .await
        .expect("ListTasks answers")
        .into_inner();

    // Then
    let info = listed
        .tasks
        .iter()
        .find(|t| t.task_id == task.id.0)
        .expect("the task is listed");
    assert_eq!(info.session_id, "orchestrator-1");
    assert_eq!(
        info.labels.get(LABEL_HOST).map(String::as_str),
        Some(DEVBOX)
    );
    assert!(info.kept);
    assert!(info.finished_unix_ms > 0);
    assert_eq!(info.log_next_offset, 1);
    let log_channel = info
        .channels
        .iter()
        .find(|c| c.channel_id == "log")
        .expect("a log channel");
    assert_eq!(log_channel.kind, ChannelKindProto::ChannelKindLog as i32);
}

/// Writes one line tagged as a start step beginning, and completes.
struct WritesATaggedLine;

#[async_trait]
impl TaskBody for WritesATaggedLine {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.log().expect("spawned with a log").append_tagged(
            LogStream::Info,
            "Cloning repository",
            LogTag {
                kind: "start.step".to_string(),
                attributes: [("step", "clone"), ("boundary", "begin")]
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect(),
            },
        );
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

/// A line's tag as the wire test compares it: kind plus sorted attributes.
type LineTag = Option<(String, Vec<(String, String)>)>;

#[tokio::test]
async fn read_task_output_answers_a_lines_tag() {
    // Given — a task whose log holds one tagged line
    let registry = MemTasks::new();
    let task = registry
        .spawn_with(
            Box::new(WritesATaggedLine),
            a_host_task_spec(DEVBOX, "orchestrator-1"),
        )
        .await;
    let mut status = task.status_watch();
    tokio::time::timeout(WAIT, async {
        while !status.borrow().is_terminal() {
            status.changed().await.expect("status channel open");
        }
    })
    .await
    .expect("the task ends");

    // When
    let answer = a_service(&registry)
        .read_task_output(Request::direct(ReadTaskOutputRequest {
            session_token: TOKEN.to_string(),
            task_id: task.id.0.clone(),
            tail: 1,
            ..Default::default()
        }))
        .await
        .expect("ReadTaskOutput answers")
        .into_inner();

    // Then
    let tags: Vec<LineTag> = answer
        .lines
        .iter()
        .map(|line| {
            line.tag.as_ref().map(|tag| {
                let mut attributes: Vec<(String, String)> = tag
                    .attributes
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
                attributes.sort();
                (tag.kind.clone(), attributes)
            })
        })
        .collect();
    assert_eq!(
        tags,
        vec![Some((
            "start.step".to_string(),
            vec![
                ("boundary".to_string(), "begin".to_string()),
                ("step".to_string(), "clone".to_string()),
            ]
        ))]
    );
}
