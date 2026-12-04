//! Kept tasks: they outlive the registry's 200-task window, they are written to the registry's store
//! and restored by the next registry on the same store, and a task that was still running when its
//! registry stopped is restored failed. `list_matching` filters by kind, host label, session and state.
//!
//! The store is an in-memory `MemFs`; no disk.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_task::{
    LogStream, Retention, TaskBody, TaskContext, TaskFilter, TaskHandle, TaskLabels, TaskRegistry,
    TaskSpec, TaskState, TaskStatus, TaskStore, DAEMON_RESTARTED, LABEL_HOST,
};

const WAIT: Duration = Duration::from_secs(30);

/// A body that writes `lines` to its log as info lines and completes with exit 0.
struct WritesLinesThenCompletes {
    lines: Vec<&'static str>,
}

#[async_trait]
impl TaskBody for WritesLinesThenCompletes {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let log = ctx.log().expect("spawned with a log");
        for line in self.lines {
            log.append(LogStream::Info, line);
        }
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

/// A body that writes one line and then runs until it is cancelled.
struct RunsUntilCancelled;

#[async_trait]
impl TaskBody for RunsUntilCancelled {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.log()
            .expect("spawned with a log")
            .append(LogStream::Info, "working");
        ctx.cancel_token().cancelled().await;
        TaskStatus::Cancelled
    }
}

fn a_store() -> Arc<TaskStore> {
    Arc::new(TaskStore::new(
        Arc::new(tddy_fs::MemFs::new()),
        PathBuf::from("/data/tasks"),
    ))
}

fn a_kept_spec(kind: &str, host: &str) -> TaskSpec {
    let mut labels = TaskLabels::default();
    labels.0.insert(LABEL_HOST.to_string(), host.to_string());
    TaskSpec {
        kind: kind.to_string(),
        session_id: "orchestrator-1".to_string(),
        labels,
        retention: Retention::Kept,
        with_log: true,
        ..Default::default()
    }
}

async fn wait_terminal(handle: &TaskHandle) -> TaskStatus {
    let mut status = handle.status_watch();
    tokio::time::timeout(WAIT, async {
        loop {
            if status.borrow().is_terminal() {
                return status.borrow().clone();
            }
            status
                .changed()
                .await
                .expect("the task's status channel stays open");
        }
    })
    .await
    .expect("the task ends")
}

async fn wait_for_info_line(handle: &TaskHandle, text: &str) {
    let deadline = tokio::time::Instant::now() + WAIT;
    while !handle
        .log()
        .expect("spawned with a log")
        .read(0, 100)
        .lines
        .iter()
        .any(|line| line.text == text)
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the log never showed {text:?}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn a_kept_task_outlives_three_hundred_later_terminal_tasks() {
    // Given — a finished kept task
    let registry = TaskRegistry::new().with_store(a_store());
    let kept = registry
        .spawn_with(
            WritesLinesThenCompletes {
                lines: vec!["done"],
            },
            a_kept_spec("host_start", "laptop/coder/acct/ada/devbox"),
        )
        .await;
    wait_terminal(&kept).await;

    // When — 300 ordinary terminal tasks follow it
    for n in 0..300 {
        registry
            .create_terminal_task(
                format!("execute_tool:Read#{n}"),
                "orchestrator-1",
                None,
                TaskStatus::Completed { exit_code: Some(0) },
            )
            .await;
    }

    // Then
    let still_there = registry
        .get(&kept.id)
        .await
        .expect("the kept task is still registered");
    assert_eq!(still_there.retention(), Retention::Kept);
}

#[tokio::test]
async fn a_kept_task_and_its_log_are_restored_by_a_new_registry_on_the_same_store() {
    // Given — a kept task that finished on one registry
    let store = a_store();
    let first = TaskRegistry::new().with_store(Arc::clone(&store));
    let task = first
        .spawn_with(
            WritesLinesThenCompletes {
                lines: vec!["Workspace build started", "Workspace is running"],
            },
            a_kept_spec("host_start", "laptop/coder/acct/ada/devbox"),
        )
        .await;
    wait_terminal(&task).await;

    // When — the next registry restores from the same store
    let next = TaskRegistry::new().with_store(store);
    let restored_count = next.restore_kept().await.expect("restore succeeds");
    let restored = next.get(&task.id).await.expect("the task is restored");

    // Then
    assert_eq!(restored_count, 1);
    assert_eq!(
        restored.status(),
        TaskStatus::Completed { exit_code: Some(0) }
    );
    assert_eq!(restored.kind, "host_start");
    assert_eq!(
        restored.labels().get(LABEL_HOST),
        Some("laptop/coder/acct/ada/devbox")
    );
    let texts: Vec<String> = restored
        .log()
        .expect("the restored task keeps its log")
        .read(0, 100)
        .lines
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(
        texts,
        vec!["Workspace build started", "Workspace is running"]
    );
    assert!(restored.finished_unix_ms().is_some());
}

#[tokio::test]
async fn a_task_running_when_the_registry_stopped_is_restored_failed_daemon_restarted() {
    // Given — a kept task still running on the first registry
    let store = a_store();
    let first = TaskRegistry::new().with_store(Arc::clone(&store));
    let task = first
        .spawn_with(
            RunsUntilCancelled,
            a_kept_spec("host_stop", "laptop/vm/build-box"),
        )
        .await;
    wait_for_info_line(&task, "working").await;

    // When — another registry restores from the same store
    let next = TaskRegistry::new().with_store(store);
    next.restore_kept().await.expect("restore succeeds");

    // Then
    let restored = next.get(&task.id).await.expect("the task is restored");
    assert_eq!(
        restored.status(),
        TaskStatus::Failed {
            message: DAEMON_RESTARTED.to_string()
        }
    );
}

#[tokio::test]
async fn list_matching_filters_by_kind_prefix_host_session_and_state() {
    // Given — tasks of two kinds, on two hosts, for two sessions, one still running
    let registry = TaskRegistry::new().with_store(a_store());
    let devbox_start = registry
        .spawn_with(
            WritesLinesThenCompletes { lines: vec![] },
            a_kept_spec("host_start", "laptop/coder/acct/ada/devbox"),
        )
        .await;
    let vm_stop = registry
        .spawn_with(
            RunsUntilCancelled,
            a_kept_spec("host_stop", "laptop/vm/build-box"),
        )
        .await;
    let other_session = registry
        .spawn_with(
            WritesLinesThenCompletes { lines: vec![] },
            TaskSpec {
                session_id: "someone-else".to_string(),
                ..a_kept_spec("host_start", "laptop/coder/acct/ada/devbox")
            },
        )
        .await;
    wait_terminal(&devbox_start).await;
    wait_terminal(&other_session).await;
    wait_for_info_line(&vm_stop, "working").await;

    // When
    let host_tasks = registry
        .list_matching(&TaskFilter {
            kind_prefix: Some("host_".to_string()),
            ..Default::default()
        })
        .await;
    let devbox = registry
        .list_matching(&TaskFilter {
            host: Some("laptop/coder/acct/ada/devbox".to_string()),
            session_id: Some("orchestrator-1".to_string()),
            ..Default::default()
        })
        .await;
    let running = registry
        .list_matching(&TaskFilter {
            states: vec![TaskState::Running],
            ..Default::default()
        })
        .await;

    // Then
    assert_eq!(host_tasks.len(), 3);
    assert_eq!(
        devbox.iter().map(|h| h.id.clone()).collect::<Vec<_>>(),
        vec![devbox_start.id.clone()]
    );
    assert_eq!(
        running.iter().map(|h| h.id.clone()).collect::<Vec<_>>(),
        vec![vm_stop.id.clone()]
    );
}
