//! The `activity` watch kind: a session's tool calls as watch events — one event per call, when
//! the call ends — each made from its activity row with input and output cut to size, and the
//! optional filter that narrows them.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

use pretty_assertions::assert_eq;
use serde_json::json;
use tddy_changeset_format::agent_activity::AgentActivityRecord;
use tddy_changeset_format::agent_activity::{
    ActivityItemNotice, ActivityStatus, ACTIVITY_TEXT_MAX_BYTES,
};
use tddy_session_activity::api::session_watches::WatchKind;
use tddy_session_activity_rules::activity_filter::{ActivityFilter, ActivityFilterRefusal};

// ── the world ────────────────────────────────────────────────────────────────────────────────

fn a_call(tool_name: &str, input: serde_json::Value) -> AgentActivityRecord {
    AgentActivityRecord {
        call_id: "call-1".to_string(),
        tool_name: tool_name.to_string(),
        input,
        status: "completed".to_string(),
        result: serde_json::Value::Null,
        error_message: String::new(),
        started_unix_ms: 1_790_000_000_000,
        completed_unix_ms: 1_790_000_001_000,
        source: "hook".to_string(),
        head_commit: String::new(),
        activity_seq: 0,
        changed_paths: Vec::new(),
    }
}

fn completed_with(mut call: AgentActivityRecord, result: serde_json::Value) -> AgentActivityRecord {
    call.status = "completed".to_string();
    call.result = result;
    call.completed_unix_ms = 1_790_000_001_000;
    call
}

fn failed_with(mut call: AgentActivityRecord, message: &str) -> AgentActivityRecord {
    call.status = "error".to_string();
    call.error_message = message.to_string();
    call
}

fn a_shell_call(command: &str) -> AgentActivityRecord {
    a_call("Bash", json!({ "command": command }))
}

fn an_edit_of(path: &str) -> AgentActivityRecord {
    let mut call = a_call("Edit", json!({ "file_path": path }));
    call.changed_paths = vec![path.to_string()];
    completed_with(call, json!("ok"))
}

fn notice(record: AgentActivityRecord) -> ActivityItemNotice {
    // Only a call that has ended is reported: every record the tests hand here is terminal.
    ActivityItemNotice::of_record(&record).expect("the record is a call's end")
}

fn a_filter() -> ActivityFilter {
    ActivityFilter::default()
}

// ── the kind ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn activity_is_a_watch_kind_the_tools_take_by_name() {
    assert_eq!(WatchKind::parse("activity"), Some(WatchKind::Activity));
    assert!(WatchKind::ALL.contains(&WatchKind::Activity));
}

// ── the notice ───────────────────────────────────────────────────────────────────────────────

#[test]
fn a_call_that_has_not_ended_reports_no_event() {
    let mut running = a_call("Bash", json!({ "command": "cargo test" }));
    running.status = "running".to_string();
    running.completed_unix_ms = 0;

    assert_eq!(ActivityItemNotice::of_record(&running), None);
}

#[test]
fn a_completed_call_carries_its_result_as_text() {
    let item = notice(completed_with(
        a_shell_call("echo REPORT: done"),
        json!("REPORT: done\n"),
    ));

    assert_eq!(item.status, ActivityStatus::Completed);
    assert_eq!(item.output, "REPORT: done\n");
}

#[test]
fn a_completed_call_carries_its_command_as_input() {
    let item = notice(completed_with(
        a_shell_call("cargo test -p tddy-session-activity"),
        json!(""),
    ));

    assert_eq!(item.tool_name, "Bash");
    assert_eq!(item.input, "cargo test -p tddy-session-activity");
}

#[test]
fn a_failed_call_carries_its_error_message_as_output() {
    let item = notice(failed_with(a_shell_call("false"), "exit status 1"));

    assert_eq!(item.status, ActivityStatus::Error);
    assert_eq!(item.output, "exit status 1");
}

#[test]
fn a_call_that_is_not_a_shell_call_carries_its_input_as_json() {
    let item = notice(a_call("Read", json!({ "file_path": "src/lib.rs" })));

    assert_eq!(item.input, r#"{"file_path":"src/lib.rs"}"#);
}

#[test]
fn an_edit_reports_the_paths_it_changed() {
    let item = notice(an_edit_of("packages/a/src/lib.rs"));

    assert_eq!(
        item.changed_paths,
        vec!["packages/a/src/lib.rs".to_string()]
    );
}

#[test]
fn a_long_output_is_cut_to_the_event_limit_and_marked_truncated() {
    let long = "x".repeat(ACTIVITY_TEXT_MAX_BYTES * 3);
    let item = notice(completed_with(a_shell_call("yes"), json!(long)));

    assert!(item.output.len() <= ACTIVITY_TEXT_MAX_BYTES);
    assert!(item.output.starts_with("xxxx"));
    assert!(item.truncated);
}

#[test]
fn a_cut_never_splits_a_character() {
    let long = "é".repeat(ACTIVITY_TEXT_MAX_BYTES);
    let item = notice(completed_with(a_shell_call("yes é"), json!(long)));

    assert!(item.output.len() <= ACTIVITY_TEXT_MAX_BYTES);
    assert!(item.output.chars().all(|c| c == 'é'));
    assert!(item.truncated);
}

// ── the filter ───────────────────────────────────────────────────────────────────────────────

#[test]
fn an_empty_filter_matches_every_call() {
    assert!(a_filter().matches(&notice(a_shell_call("ls"))));
    assert!(a_filter().matches(&notice(an_edit_of("a.rs"))));
}

#[test]
fn a_tool_name_filter_matches_only_that_tool() {
    let filter = ActivityFilter {
        tool_names: vec!["Bash".to_string()],
        ..a_filter()
    };

    assert!(filter.matches(&notice(a_shell_call("ls"))));
    assert!(!filter.matches(&notice(an_edit_of("a.rs"))));
}

#[test]
fn a_status_filter_matches_only_calls_in_that_status() {
    let filter = ActivityFilter {
        statuses: vec![ActivityStatus::Error],
        ..a_filter()
    };

    assert!(filter.matches(&notice(failed_with(a_shell_call("false"), "exit 1"))));
    assert!(!filter.matches(&notice(completed_with(a_shell_call("false"), json!("")))));
}

#[test]
fn a_text_filter_matches_a_report_line_in_the_output() {
    let filter = ActivityFilter {
        text: Some("^REPORT:".to_string()),
        ..a_filter()
    };

    let reported = completed_with(
        a_shell_call("./step"),
        json!("building\nREPORT: n3 green\n"),
    );
    let silent = completed_with(
        a_shell_call("./step"),
        json!("building\nnot a REPORT: line\n"),
    );

    assert!(filter.matches(&notice(reported)));
    assert!(!filter.matches(&notice(silent)));
}

#[test]
fn a_text_filter_matches_the_command_too() {
    let filter = ActivityFilter {
        text: Some("cargo test".to_string()),
        ..a_filter()
    };

    assert!(filter.matches(&notice(a_shell_call("cargo test -p x"))));
}

#[test]
fn a_path_filter_matches_an_edit_under_that_prefix_only() {
    let filter = ActivityFilter {
        paths: vec!["packages/a/".to_string()],
        ..a_filter()
    };

    assert!(filter.matches(&notice(an_edit_of("packages/a/src/lib.rs"))));
    assert!(!filter.matches(&notice(an_edit_of("packages/b/src/lib.rs"))));
    assert!(!filter.matches(&notice(a_shell_call("ls packages/a/"))));
}

#[test]
fn every_field_of_a_filter_must_match() {
    let filter = ActivityFilter {
        tool_names: vec!["Bash".to_string()],
        statuses: vec![ActivityStatus::Completed],
        text: Some("^REPORT:".to_string()),
        paths: Vec::new(),
        ..a_filter()
    };

    let report = completed_with(a_shell_call("./r"), json!("REPORT: ok"));
    let errored = failed_with(a_shell_call("./r"), "exit 1");

    assert!(filter.matches(&notice(report)));
    assert!(!filter.matches(&notice(errored)));
}

#[test]
fn a_filter_whose_text_is_not_a_regular_expression_is_refused() {
    let refused = ActivityFilter {
        text: Some("REPORT:(".to_string()),
        ..a_filter()
    }
    .validated();

    assert!(matches!(
        refused,
        Err(ActivityFilterRefusal::InvalidText(_))
    ));
}

#[test]
fn statuses_are_named_as_the_tools_take_them() {
    assert_eq!(
        ActivityStatus::parse("completed"),
        Some(ActivityStatus::Completed)
    );
    assert_eq!(ActivityStatus::parse("error"), Some(ActivityStatus::Error));
    assert_eq!(ActivityStatus::parse("running"), None);
    assert_eq!(ActivityStatus::parse("done"), None);
}
