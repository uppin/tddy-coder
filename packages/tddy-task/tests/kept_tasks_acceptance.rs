//! Kept tasks: they outlive the registry's 200-task window, they are written to the registry's store
//! and restored by the next registry on the same store, and a task that was still running when its
//! registry stopped is restored failed. `list_matching` filters by kind, host label, session and state.
//!
//! The store is an in-memory `MemFs`; no disk.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_fs_contract::FsMetadata;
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
        Arc::new(tddy_fs_testing::MemFs::new()),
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

/// A file system where nothing can be read or written: the store is broken.
#[derive(Debug)]
struct BrokenFs;

/// Every operation refuses with the same named failure.
fn the_store_is_broken() -> io::Error {
    io::Error::other("the store's disk is broken")
}

impl tddy_fs_contract::Fs for BrokenFs {
    fn read(&self, _path: &Path) -> io::Result<Vec<u8>> {
        Err(the_store_is_broken())
    }

    fn read_to_string(&self, _path: &Path) -> io::Result<String> {
        Err(the_store_is_broken())
    }

    fn write(&self, _path: &Path, _contents: &[u8]) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn create_new(&self, _path: &Path, _contents: &[u8]) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn create_new_with_mode(&self, _path: &Path, _contents: &[u8], _mode: u32) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn append(&self, _path: &Path, _contents: &[u8]) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn write_atomic(&self, _path: &Path, _contents: &[u8], _mode: Option<u32>) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn create_dir_all_with_mode(&self, _path: &Path, _mode: u32) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn create_dir_all(&self, _path: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn hard_link(&self, _original: &Path, _link: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn copy(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn remove_file(&self, _path: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn remove_dir(&self, _path: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn remove_dir_all(&self, _path: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn rename(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn metadata_follow(&self, _path: &Path) -> io::Result<FsMetadata> {
        Err(the_store_is_broken())
    }

    fn metadata(&self, _path: &Path) -> io::Result<FsMetadata> {
        Err(the_store_is_broken())
    }

    fn read_dir(&self, _path: &Path) -> io::Result<Vec<PathBuf>> {
        Err(the_store_is_broken())
    }

    fn set_mode(&self, _path: &Path, _mode: u32) -> io::Result<()> {
        Err(the_store_is_broken())
    }

    fn canonicalize(&self, _path: &Path) -> io::Result<PathBuf> {
        Err(the_store_is_broken())
    }
}

/// A store backed by the broken file system.
fn a_broken_store() -> Arc<TaskStore> {
    Arc::new(TaskStore::new(
        Arc::new(BrokenFs),
        PathBuf::from("/data/tasks"),
    ))
}

#[tokio::test]
async fn a_kept_task_ends_failed_naming_the_error_when_its_store_is_broken() {
    // Given — a registry whose store cannot be written
    let registry = TaskRegistry::new().with_store(a_broken_store());

    // When — a kept task is spawned on it
    let task = registry
        .spawn_with(
            WritesLinesThenCompletes {
                lines: vec!["done"],
            },
            a_kept_spec("host_start", "laptop/coder/acct/ada/devbox"),
        )
        .await;
    let end = wait_terminal(&task).await;

    // Then — the task is registered and failed, the store's error named in its status
    let registered = registry
        .get(&task.id)
        .await
        .expect("the failed task is still registered");
    match registered.status() {
        TaskStatus::Failed { message } => assert!(
            message.contains("the store's disk is broken"),
            "the failure names the store's error, got {message:?}"
        ),
        other => panic!("expected a failed task, got {other:?}"),
    }
    assert_eq!(
        end,
        registered.status(),
        "the task ends Failed straight away"
    );
}

#[tokio::test]
async fn forgetting_a_kept_task_removes_it_and_its_stored_record() {
    // Given — a kept task that finished on a registry with a store (a failed session start the user
    // dismisses, `#start-tab` 3/8)
    let store = a_store();
    let registry = TaskRegistry::new().with_store(Arc::clone(&store));
    let task = registry
        .spawn_with(
            WritesLinesThenCompletes {
                lines: vec!["Cloning repository", "Start failed: repository not found"],
            },
            a_kept_spec("start_session", "laptop"),
        )
        .await;
    wait_terminal(&task).await;

    // When
    registry
        .forget(&task.id)
        .await
        .expect("a kept task is forgotten");

    // Then it is gone from the registry, and a registry restored from the same store has nothing
    let next = TaskRegistry::new().with_store(store);
    let restored_count = next.restore_kept().await.expect("restore succeeds");
    assert_eq!(
        (
            registry.get(&task.id).await.is_none(),
            restored_count,
            next.get(&task.id).await.is_none()
        ),
        (true, 0, true)
    );
}
