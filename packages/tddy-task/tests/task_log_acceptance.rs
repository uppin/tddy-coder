//! A task's line log: a logged process streams its stdout and stderr into it live; it is read by
//! offset or tail, grepped with context, bounded by its byte budget, and a cancelled process ends.
//!
//! Real `/bin/sh` children; no timing assertions (a fresh script's first exec can be slow on macOS),
//! only bounded waits on observable state.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

#![cfg(unix)]

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_task::api::{LoggedProcess, LoggedProcesses};
use tddy_task::{
    GrepQuery, LogStream, OsLoggedProcesses, Retention, TaskHandle, TaskLog, TaskLogError,
    TaskRegistry, TaskSpec, TaskStatus, MAX_GREP_CONTEXT, MAX_GREP_MATCHES, MAX_READ_LINES,
};

const WAIT: Duration = Duration::from_secs(30);

/// A logged process running `script` under `/bin/sh` with only `PATH` in its environment.
fn a_shell_process(script: &str) -> LoggedProcess {
    LoggedProcess {
        program: PathBuf::from("/bin/sh"),
        args: vec![OsString::from("-c"), OsString::from(script)],
        env_clear: true,
        env: vec![(
            OsString::from("PATH"),
            OsString::from("/usr/bin:/bin:/usr/sbin:/sbin"),
        )],
        cwd: None,
    }
}

/// Spawn `process` as a task with a line log.
async fn spawn_logged(registry: &TaskRegistry, process: LoggedProcess) -> Arc<TaskHandle> {
    registry
        .spawn_boxed(
            OsLoggedProcesses.body_of(process),
            TaskSpec {
                kind: "test_process".to_string(),
                session_id: "session-a".to_string(),
                retention: Retention::Default,
                with_log: true,
                ..Default::default()
            },
        )
        .await
}

/// The texts of the `stream` lines the task's log holds.
fn texts_of(handle: &TaskHandle, stream: LogStream) -> Vec<String> {
    let log = handle.log().expect("the task has a line log");
    log.read(0, 1_000)
        .lines
        .into_iter()
        .filter(|line| line.stream == stream)
        .map(|line| line.text)
        .collect()
}

/// Wait until the task's log holds a line with `text`.
async fn wait_for_line(handle: &TaskHandle, text: &str) {
    let deadline = tokio::time::Instant::now() + WAIT;
    loop {
        let log = handle.log().expect("the task has a line log");
        if log
            .read(0, 1_000)
            .lines
            .iter()
            .any(|line| line.text == text)
        {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the log never showed {text:?}; it holds {:?}",
            log.read(0, 1_000).lines
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Wait until the task reaches a terminal status, and answer it.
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

/// A log holding `count` stdout lines `line 0` … `line <count-1>`.
fn a_log_with_lines(count: usize) -> TaskLog {
    let log = TaskLog::in_memory(tddy_task::DEFAULT_LOG_CAP_BYTES);
    for n in 0..count {
        log.append(LogStream::Stdout, &format!("line {n}"));
    }
    log
}

#[tokio::test]
async fn a_logged_process_streams_its_stdout_and_stderr_lines_in_order_while_it_runs() {
    // Given — a process that prints, then waits for a marker before printing more
    let marker = tempfile::tempdir().expect("tempdir");
    let marker_file = marker.path().join("go");
    let registry = TaskRegistry::new();
    let handle = spawn_logged(
        &registry,
        a_shell_process(&format!(
            "echo out-1; echo err-1 >&2; while [ ! -f '{m}' ]; do sleep 0.05; done; echo out-2; echo err-2 >&2",
            m = marker_file.display()
        )),
    )
    .await;

    // When — the first lines arrive while it still runs
    wait_for_line(&handle, "err-1").await;
    wait_for_line(&handle, "out-1").await;
    let status_while_running = handle.status();
    std::fs::write(&marker_file, b"").expect("write the marker");
    let end = wait_terminal(&handle).await;

    // Then — each stream's lines are there in the order printed, read while it was running
    assert_eq!(status_while_running, TaskStatus::Running);
    assert_eq!(texts_of(&handle, LogStream::Stdout), vec!["out-1", "out-2"]);
    assert_eq!(texts_of(&handle, LogStream::Stderr), vec!["err-1", "err-2"]);
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(0) });
}

#[tokio::test]
async fn a_logged_process_that_exits_non_zero_completes_with_its_exit_code() {
    // Given
    let registry = TaskRegistry::new();
    let handle = spawn_logged(&registry, a_shell_process("echo failing >&2; exit 3")).await;

    // When
    let end = wait_terminal(&handle).await;

    // Then
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(3) });
    assert_eq!(texts_of(&handle, LogStream::Stderr), vec!["failing"]);
}

#[test]
fn tail_returns_the_last_lines_and_the_offset_to_follow_from() {
    // Given
    let log = a_log_with_lines(10);

    // When
    let page = log.tail(3);

    // Then
    let offsets: Vec<u64> = page.lines.iter().map(|line| line.offset).collect();
    assert_eq!(offsets, vec![7, 8, 9]);
    assert_eq!(page.lines[0].text, "line 7");
    assert_eq!(page.next_offset, 10);
    assert_eq!(page.first_offset, 0);
    assert!(!page.truncated_before);
}

#[test]
fn reading_from_an_offset_pages_forward_and_says_where_to_resume() {
    // Given
    let log = a_log_with_lines(10);

    // When
    let page = log.read(4, 3);

    // Then
    let texts: Vec<&str> = page.lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, vec!["line 4", "line 5", "line 6"]);
    assert_eq!(page.next_offset, 10);
}

#[test]
fn a_read_is_capped_at_the_published_line_limit_even_when_asked_for_more() {
    // Given — one line past the published read limit
    let log = a_log_with_lines(MAX_READ_LINES + 1);

    // When — asked for far more lines than the limit
    let page = log.read(0, usize::MAX);

    // Then — exactly the limit's worth, the frontier still told whole
    assert_eq!(page.lines.len(), MAX_READ_LINES);
    assert_eq!(
        page.lines.last().map(|line| line.text.as_str()),
        Some(format!("line {}", MAX_READ_LINES - 1).as_str())
    );
    assert_eq!(page.next_offset, (MAX_READ_LINES + 1) as u64);
}

#[test]
fn grep_returns_each_match_with_its_context_and_stops_at_max_matches() {
    // Given
    let log = TaskLog::in_memory(tddy_task::DEFAULT_LOG_CAP_BYTES);
    for text in [
        "a ok",
        "b ERROR one",
        "c ok",
        "d ERROR two",
        "e ok",
        "f ERROR three",
    ] {
        log.append(LogStream::Stdout, text);
    }

    // When
    let result = log
        .grep(&GrepQuery {
            pattern: "ERROR \\w+".to_string(),
            case_insensitive: false,
            context_lines: 1,
            max_matches: 2,
        })
        .expect("a valid pattern");

    // Then
    let matched: Vec<&str> = result
        .matches
        .iter()
        .map(|m| m.line.text.as_str())
        .collect();
    assert_eq!(matched, vec!["b ERROR one", "d ERROR two"]);
    let first = &result.matches[0];
    assert_eq!(
        first
            .before
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["a ok"]
    );
    assert_eq!(
        first
            .after
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["c ok"]
    );
    assert!(result.truncated, "a third line matched beyond max_matches");
}

#[test]
fn grep_matches_case_insensitively_when_asked() {
    // Given
    let log = TaskLog::in_memory(tddy_task::DEFAULT_LOG_CAP_BYTES);
    log.append(LogStream::Stderr, "Error: workspace is stopped");

    // When
    let result = log
        .grep(&GrepQuery {
            pattern: "error".to_string(),
            case_insensitive: true,
            context_lines: 0,
            max_matches: 10,
        })
        .expect("a valid pattern");

    // Then
    assert_eq!(result.matches.len(), 1);
    assert_eq!(result.matches[0].line.stream, LogStream::Stderr);
    assert!(!result.truncated);
}

#[test]
fn a_grep_caps_its_matches_and_context_at_the_published_limits() {
    // Given — one matching line past the published match limit
    let log = TaskLog::in_memory(tddy_task::DEFAULT_LOG_CAP_BYTES);
    for n in 0..(MAX_GREP_MATCHES + 1) {
        log.append(LogStream::Stdout, &format!("hit {n:03}"));
    }

    // When — asked for far more matches and context than the limits
    let result = log
        .grep(&GrepQuery {
            pattern: "hit".to_string(),
            case_insensitive: false,
            context_lines: u32::MAX,
            max_matches: u32::MAX,
        })
        .expect("a valid pattern");

    // Then — exactly the limit's worth of matches, each with at most the context limit
    assert_eq!(result.matches.len(), MAX_GREP_MATCHES as usize);
    assert!(result.truncated, "the line past the limit was held back");
    let mid = &result.matches[25];
    assert_eq!(
        mid.before.len(),
        MAX_GREP_CONTEXT as usize,
        "context is capped on each side"
    );
    assert_eq!(
        mid.before[0].text,
        format!("hit {:03}", 25 - MAX_GREP_CONTEXT)
    );
}

#[test]
fn an_invalid_grep_pattern_is_refused_naming_the_error() {
    // Given
    let log = a_log_with_lines(3);

    // When
    let refused = log.grep(&GrepQuery {
        pattern: "(unclosed".to_string(),
        case_insensitive: false,
        context_lines: 0,
        max_matches: 10,
    });

    // Then
    match refused {
        Err(TaskLogError::InvalidPattern(reason)) => {
            assert!(!reason.is_empty(), "the refusal names the regex error")
        }
        other => panic!("expected an invalid-pattern refusal, got {other:?}"),
    }
}

#[test]
fn the_log_drops_its_oldest_lines_past_its_cap_and_advances_its_first_offset() {
    // Given — a 100-byte budget and 20 ten-byte lines
    let log = TaskLog::in_memory(100);

    // When
    for n in 0..20 {
        log.append(LogStream::Stdout, &format!("line-{n:04}"));
    }
    let page = log.read(0, 1_000);

    // Then — the newest lines survive, numbered as they were appended
    assert!(page.first_offset > 0, "the oldest lines were dropped");
    assert!(page.truncated_before, "offset 0 is no longer held");
    assert_eq!(
        page.lines.first().map(|l| l.offset),
        Some(page.first_offset)
    );
    assert_eq!(
        page.lines.last().map(|l| l.text.as_str()),
        Some("line-0019")
    );
    assert_eq!(page.next_offset, 20);
    let held: usize = page.lines.iter().map(|l| l.text.len()).sum();
    assert!(
        held <= 100,
        "the log keeps within its budget, held {held} bytes"
    );
}

#[tokio::test]
async fn a_follower_receives_each_line_appended_after_it_subscribed() {
    // Given
    let log = a_log_with_lines(2);
    let mut follower = log.subscribe();

    // When
    log.append(LogStream::Info, "booting");

    // Then
    let line = tokio::time::timeout(WAIT, follower.recv())
        .await
        .expect("a line arrives")
        .expect("the log is open");
    assert_eq!(
        (line.offset, line.stream, line.text.as_str()),
        (2, LogStream::Info, "booting")
    );
    assert_eq!(log.next_offset(), 3);
}

#[tokio::test]
async fn a_cancelled_logged_process_ends_cancelled_and_its_process_is_gone() {
    // Given — a long-running process that has started
    let registry = TaskRegistry::new();
    let handle = spawn_logged(&registry, a_shell_process("echo started; exec sleep 60")).await;
    wait_for_line(&handle, "started").await;
    let pids = handle.pid_slot.lock().unwrap().clone();

    // When
    assert!(
        registry.cancel_task(&handle.id).await,
        "the task is cancellable"
    );
    let end = wait_terminal(&handle).await;

    // Then
    assert_eq!(end, TaskStatus::Cancelled);
    assert!(!pids.is_empty(), "the process registered its pid");
    for pid in pids {
        let alive = unsafe { libc::kill(pid as libc::pid_t, 0) } == 0;
        assert!(!alive, "process {pid} is gone after the cancel");
    }
}
