//! The session room's `session.activity` frames fit the broadcast limit, and its activity log is
//! read incrementally.

use std::path::Path;

use prost::Message as _;
use tddy_changeset_api::api::agent_activity::{
    AgentActivityRecord, STATUS_COMPLETED, STATUS_RUNNING,
};
use tddy_daemon_livekit::session_activity_feed::{activity_frame, ActivityTail};
use tddy_fs_testing::{Fs as _, MemFs};
use tddy_livekit::broadcast::MAX_BROADCAST_PAYLOAD_BYTES;
use tddy_service::proto::activity::AgentActivityRecord as ActivityFrame;

const SESSION_DIR: &str = "/sessions/01a2-session";

fn a_bash_call(call_id: &str) -> AgentActivityRecord {
    AgentActivityRecord {
        call_id: call_id.to_string(),
        tool_name: "Bash".to_string(),
        input: serde_json::json!({ "command": "cargo test -p tddy-limits" }),
        status: STATUS_COMPLETED.to_string(),
        result: serde_json::json!({ "stdout": "test result: ok" }),
        error_message: String::new(),
        started_unix_ms: 1_796_400_000_000,
        completed_unix_ms: 1_796_400_004_000,
        source: "claude-cli".to_string(),
        head_commit: "e85ae352fc045f77883434438c9b3464c9e433b6".to_string(),
        activity_seq: 42,
        changed_paths: vec!["packages/tddy-limits/src/registry.rs".to_string()],
    }
}

fn with_a_result_of(mut call: AgentActivityRecord, bytes: usize) -> AgentActivityRecord {
    call.result = serde_json::json!({ "stdout": "x".repeat(bytes) });
    call
}

fn with_changed_paths(mut call: AgentActivityRecord, count: usize) -> AgentActivityRecord {
    call.changed_paths = (0..count)
        .map(|i| format!("packages/tddy-generated/src/module_{i:05}.rs"))
        .collect();
    call
}

fn running(mut call: AgentActivityRecord) -> AgentActivityRecord {
    call.status = STATUS_RUNNING.to_string();
    call.result = serde_json::Value::Null;
    call.completed_unix_ms = 0;
    call
}

fn decoded(frame: &[u8]) -> ActivityFrame {
    ActivityFrame::decode(frame).expect("the frame is an AgentActivityRecord")
}

fn rows(calls: &[AgentActivityRecord]) -> String {
    calls
        .iter()
        .map(|c| serde_json::to_string(c).expect("a record serializes") + "\n")
        .collect()
}

fn a_session_log_holding(fs: &MemFs, calls: &[AgentActivityRecord]) {
    fs.create_dir_all(Path::new(SESSION_DIR))
        .expect("the session dir");
    fs.write(&log_path(), rows(calls).as_bytes())
        .expect("the log is written");
}

fn appending(fs: &MemFs, text: &str) {
    fs.append(&log_path(), text.as_bytes())
        .expect("the log grows");
}

fn log_path() -> std::path::PathBuf {
    Path::new(SESSION_DIR).join(tddy_changeset_api::api::agent_activity::AGENT_ACTIVITY_FILENAME)
}

fn call_ids(calls: &[AgentActivityRecord]) -> Vec<&str> {
    calls.iter().map(|c| c.call_id.as_str()).collect()
}

#[test]
fn a_call_whose_result_is_twenty_kib_is_framed_under_the_broadcast_limit() {
    // Given
    let call = with_a_result_of(a_bash_call("toolu_large"), 20 * 1024);

    // When
    let frame = activity_frame(call, MAX_BROADCAST_PAYLOAD_BYTES);

    // Then
    let sent = decoded(&frame);
    assert!(
        frame.len() <= MAX_BROADCAST_PAYLOAD_BYTES,
        "{} bytes",
        frame.len()
    );
    assert_eq!(
        (
            sent.call_id.as_str(),
            sent.status.as_str(),
            sent.activity_seq,
            sent.input,
            sent.result
        ),
        ("toolu_large", STATUS_COMPLETED, 42, None, None)
    );
}

#[test]
fn a_small_call_is_framed_with_every_field_but_its_bodies() {
    // Given
    let call = a_bash_call("toolu_small");

    // When
    let sent = decoded(&activity_frame(call.clone(), MAX_BROADCAST_PAYLOAD_BYTES));

    // Then
    assert_eq!(
        sent,
        ActivityFrame {
            input: None,
            result: None,
            ..tddy_service::agent_activity_to_proto(call)
        }
    );
}

#[test]
fn a_call_whose_changed_paths_exceed_the_limit_is_framed_with_the_first_of_them() {
    // Given an edit that touched two thousand files
    let call = with_changed_paths(a_bash_call("toolu_codegen"), 2_000);
    let all_paths = call.changed_paths.clone();

    // When
    let frame = activity_frame(call, MAX_BROADCAST_PAYLOAD_BYTES);

    // Then
    let sent = decoded(&frame);
    assert!(
        frame.len() <= MAX_BROADCAST_PAYLOAD_BYTES,
        "{} bytes",
        frame.len()
    );
    assert!(
        !sent.changed_paths.is_empty(),
        "some paths survive the trim"
    );
    assert_eq!(
        sent.changed_paths[..],
        all_paths[..sent.changed_paths.len()]
    );
}

#[test]
fn a_tail_returns_only_the_calls_appended_since_its_last_read_and_reads_only_their_bytes() {
    // Given a tail that has read a log of three calls
    let fs = MemFs::new();
    a_session_log_holding(
        &fs,
        &[
            a_bash_call("toolu_1"),
            a_bash_call("toolu_2"),
            a_bash_call("toolu_3"),
        ],
    );
    let mut tail = ActivityTail::of_session(Path::new(SESSION_DIR));
    let first = tail.read_new(&fs).expect("the first read");
    let appended = rows(&[a_bash_call("toolu_4"), a_bash_call("toolu_5")]);
    appending(&fs, &appended);
    let read_before = fs.bytes_read();

    // When
    let second = tail.read_new(&fs).expect("the second read");

    // Then
    assert_eq!(call_ids(&first), vec!["toolu_1", "toolu_2", "toolu_3"]);
    assert_eq!(call_ids(&second), vec!["toolu_4", "toolu_5"]);
    assert_eq!(fs.bytes_read() - read_before, appended.len() as u64);
}

#[test]
fn a_completion_appended_with_its_start_returns_the_call_once_in_its_latest_state() {
    // Given a tail that has read an empty log
    let fs = MemFs::new();
    a_session_log_holding(&fs, &[]);
    let mut tail = ActivityTail::of_session(Path::new(SESSION_DIR));
    let _ = tail.read_new(&fs).expect("the first read");
    appending(
        &fs,
        &rows(&[running(a_bash_call("toolu_1")), a_bash_call("toolu_1")]),
    );

    // When
    let calls = tail.read_new(&fs).expect("the second read");

    // Then
    assert_eq!(
        calls
            .iter()
            .map(|c| (c.call_id.as_str(), c.status.as_str()))
            .collect::<Vec<_>>(),
        vec![("toolu_1", STATUS_COMPLETED)]
    );
}

#[test]
fn a_row_still_being_written_is_left_for_the_next_read() {
    // Given a tail that has read a log of one call
    let fs = MemFs::new();
    a_session_log_holding(&fs, &[a_bash_call("toolu_1")]);
    let mut tail = ActivityTail::of_session(Path::new(SESSION_DIR));
    let _ = tail.read_new(&fs).expect("the first read");
    let row = rows(&[a_bash_call("toolu_2")]);
    let (partial, rest) = row.split_at(row.len() / 2);

    // When the writer has written half a row, and then the rest
    appending(&fs, partial);
    let mid_write = tail.read_new(&fs).expect("a read mid-write");
    appending(&fs, rest);
    let after = tail.read_new(&fs).expect("a read after the write");

    // Then
    assert_eq!(
        (call_ids(&mid_write), call_ids(&after)),
        (vec![], vec!["toolu_2"])
    );
}

#[test]
fn a_tail_over_a_truncated_log_reads_it_again_from_the_start() {
    // Given a tail that has read a log of three calls
    let fs = MemFs::new();
    a_session_log_holding(
        &fs,
        &[
            a_bash_call("toolu_1"),
            a_bash_call("toolu_2"),
            a_bash_call("toolu_3"),
        ],
    );
    let mut tail = ActivityTail::of_session(Path::new(SESSION_DIR));
    let _ = tail.read_new(&fs).expect("the first read");

    // When the log is rewritten shorter
    a_session_log_holding(&fs, &[a_bash_call("toolu_9")]);
    let calls = tail.read_new(&fs).expect("the read after truncation");

    // Then
    assert_eq!(call_ids(&calls), vec!["toolu_9"]);
}
