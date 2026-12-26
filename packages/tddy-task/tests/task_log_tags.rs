//! Tagged log lines: a line may carry a structured tag — a kind and string attributes — beside its
//! human text, so a reader can tell what the line reports without parsing the text. A tag is kept in
//! memory, sent to followers, written to a persisted log and read back, and survives a restore. A log
//! written before tags existed still reads, every line untagged.
//!
//! The persisted logs live in an in-memory `MemFs`; no disk.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_task::{
    LogStream, LogTag, Retention, TaskBody, TaskContext, TaskLog, TaskRegistry, TaskSpec,
    TaskStatus, TaskStore,
};

const WAIT: Duration = Duration::from_secs(30);
const A_ROOMY_CAP: usize = 64 * 1024;

fn a_tag(kind: &str, attributes: &[(&str, &str)]) -> LogTag {
    LogTag {
        kind: kind.to_string(),
        attributes: attributes
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn a_clone_beginning() -> LogTag {
    a_tag("start.step", &[("step", "clone"), ("boundary", "begin")])
}

/// What a log holds, as (text, tag) pairs.
fn texts_and_tags(log: &TaskLog) -> Vec<(String, Option<LogTag>)> {
    log.read(0, 100)
        .lines
        .into_iter()
        .map(|line| (line.text, line.tag))
        .collect()
}

#[test]
fn a_tagged_line_reads_back_with_its_kind_and_attributes() {
    // Given
    let log = TaskLog::in_memory(A_ROOMY_CAP);

    // When
    log.append_tagged(LogStream::Info, "Cloning repository", a_clone_beginning());

    // Then
    assert_eq!(
        texts_and_tags(&log),
        vec![("Cloning repository".to_string(), Some(a_clone_beginning()))]
    );
}

#[test]
fn an_untagged_line_reads_back_without_a_tag() {
    // Given
    let log = TaskLog::in_memory(A_ROOMY_CAP);

    // When
    log.append(LogStream::Stdout, "plain output");

    // Then
    assert_eq!(
        texts_and_tags(&log),
        vec![("plain output".to_string(), None)]
    );
}

#[tokio::test]
async fn a_follower_receives_a_lines_tag() {
    // Given
    let log = TaskLog::in_memory(A_ROOMY_CAP);
    let mut follower = log.subscribe();

    // When
    log.append_tagged(LogStream::Info, "Cloning repository", a_clone_beginning());

    // Then
    let followed = tokio::time::timeout(WAIT, follower.recv())
        .await
        .expect("a line within the wait")
        .expect("the follower is open");
    assert_eq!(followed.tag, Some(a_clone_beginning()));
}

#[test]
fn a_persisted_logs_tagged_line_reads_back_from_its_file() {
    // Given
    let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs_testing::MemFs::new());
    let path = PathBuf::from("/data/tasks/t-1/log.jsonl");
    TaskLog::persisted(Arc::clone(&fs), path.clone(), A_ROOMY_CAP)
        .expect("a persisted log")
        .append_tagged(LogStream::Info, "Cloning repository", a_clone_beginning());

    // When — the file is loaded again
    let reloaded = TaskLog::persisted(fs, path, A_ROOMY_CAP).expect("the log reloads");

    // Then
    assert_eq!(
        texts_and_tags(&reloaded),
        vec![("Cloning repository".to_string(), Some(a_clone_beginning()))]
    );
}

/// Writes one tagged line and completes.
struct WritesATaggedLine;

#[async_trait]
impl TaskBody for WritesATaggedLine {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.log().expect("spawned with a log").append_tagged(
            LogStream::Info,
            "Cloning repository",
            a_clone_beginning(),
        );
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

fn a_store() -> Arc<TaskStore> {
    Arc::new(TaskStore::new(
        Arc::new(tddy_fs_testing::MemFs::new()),
        PathBuf::from("/data/tasks"),
    ))
}

#[tokio::test]
async fn a_kept_tasks_tagged_lines_survive_a_restore() {
    // Given — a kept task that wrote a tagged line, on a store
    let store = a_store();
    let first = TaskRegistry::new().with_store(Arc::clone(&store));
    let task = first
        .spawn_with(
            WritesATaggedLine,
            TaskSpec {
                kind: "start_session".to_string(),
                retention: Retention::Kept,
                with_log: true,
                ..Default::default()
            },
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

    // When — the next registry restores from the same store
    let next = TaskRegistry::new().with_store(store);
    next.restore_kept().await.expect("restore succeeds");
    let restored = next.get(&task.id).await.expect("the task is restored");

    // Then
    assert_eq!(
        texts_and_tags(&restored.log().expect("the restored task has its log")),
        vec![("Cloning repository".to_string(), Some(a_clone_beginning()))]
    );
}

#[test]
fn a_log_written_before_tags_existed_still_reads() {
    // Given — a log file in the format written before lines had tags
    let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs_testing::MemFs::new());
    let path = PathBuf::from("/data/tasks/t-old/log.jsonl");
    fs.create_dir_all(path.parent().expect("a parent"))
        .expect("the task directory");
    fs.write(
        &path,
        b"{\"offset\":0,\"unix_ms\":1,\"stream\":\"stdout\",\"text\":\"before tags\"}\n",
    )
    .expect("the old log is written");

    // When
    let log = TaskLog::persisted(fs, path, A_ROOMY_CAP).expect("the old log loads");

    // Then
    assert_eq!(
        texts_and_tags(&log),
        vec![("before tags".to_string(), None)]
    );
}
