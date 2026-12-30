//! What a start's task log says for each event the start streams: one human line per event that
//! tells progress, each tagged so a reader (the session's Progress tab, the session list) can tell
//! steps, clone progress, remote calls and the end apart without parsing text. Keep-alives and
//! attachment progress write nothing; clone progress is thinned to stage changes and 5 % steps.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md

use std::collections::BTreeMap;

use pretty_assertions::assert_eq;
use tddy_agent_launch::start_task_log::{
    start_end_line, StartLogLine, StartLogRenderer, START_CALL_TAG, START_CLONE_TAG, START_END_TAG,
    START_STEP_TAG, START_WORKTREE_TAG,
};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::start_phase::{Boundary, Step};
use tddy_service_interface::proto::session::start_remote_call::Outcome;
use tddy_service_interface::proto::session::start_remote_call_activity::Activity;
use tddy_service_interface::proto::session::start_session_event::Event;
use tddy_service_interface::proto::session::{
    BranchConflict, CloneProgress, StartKeepAlive, StartPhase, StartRemoteCall,
    StartRemoteCallActivity, StartRemoteCallStarted, StartSessionEvent, StartSessionResponse,
    StartWorktreeReady,
};
use tddy_task_handle::task_log::LogStream;

// ---------------------------------------------------------------------------------------------
// Events, as a start streams them

fn an_event(event: Event) -> StartSessionEvent {
    StartSessionEvent { event: Some(event) }
}

fn a_step(step: Step, boundary: Boundary) -> StartSessionEvent {
    a_waiting_step(step, boundary, "")
}

fn a_waiting_step(step: Step, boundary: Boundary, detail: &str) -> StartSessionEvent {
    an_event(Event::Phase(StartPhase {
        step: step as i32,
        boundary: boundary as i32,
        detail: detail.to_string(),
    }))
}

fn clone_progress(stage: &str, percent: u32) -> StartSessionEvent {
    an_event(Event::CloneProgress(CloneProgress {
        stage: stage.to_string(),
        percent,
        ..Default::default()
    }))
}

fn a_call_starting(call_id: u64, host: &str, command: &str) -> StartSessionEvent {
    an_event(Event::RemoteCallActivity(StartRemoteCallActivity {
        call_id,
        activity: Some(Activity::Started(StartRemoteCallStarted {
            host: host.to_string(),
            command: command.to_string(),
        })),
    }))
}

fn a_calls_stderr(call_id: u64, line: &str) -> StartSessionEvent {
    an_event(Event::RemoteCallActivity(StartRemoteCallActivity {
        call_id,
        activity: Some(Activity::StderrLine(line.to_string())),
    }))
}

fn a_call_ended(
    call_id: u64,
    host: &str,
    command: &str,
    outcome: Outcome,
    exit_code: i32,
    duration_ms: u64,
) -> StartSessionEvent {
    an_event(Event::RemoteCall(StartRemoteCall {
        call_id,
        host: host.to_string(),
        command: command.to_string(),
        outcome: outcome as i32,
        exit_code,
        duration_ms,
        ..Default::default()
    }))
}

// ---------------------------------------------------------------------------------------------
// What the log says

/// A line as a reader sees it: its stream, its text, and its tag's kind and attributes.
#[derive(Debug, PartialEq, Eq)]
struct Said {
    stream: LogStream,
    text: String,
    kind: Option<String>,
    attributes: BTreeMap<String, String>,
}

fn said(line: StartLogLine) -> Said {
    let (kind, attributes) = match line.tag {
        Some(tag) => (Some(tag.kind), tag.attributes),
        None => (None, BTreeMap::new()),
    };
    Said {
        stream: line.stream,
        text: line.text,
        kind,
        attributes,
    }
}

fn a_line(stream: LogStream, text: &str, kind: &str, attributes: &[(&str, &str)]) -> Said {
    Said {
        stream,
        text: text.to_string(),
        kind: Some(kind.to_string()),
        attributes: attributes
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    }
}

/// Every line the renderer writes for `events`, in order.
fn what_the_log_says(events: &[StartSessionEvent]) -> Vec<Said> {
    let mut renderer = StartLogRenderer::new();
    events
        .iter()
        .flat_map(|event| renderer.lines_for(event))
        .map(said)
        .collect()
}

/// The tag kind and the chosen attribute of every line written for `events`.
fn kinds_and(attribute: &str, events: &[StartSessionEvent]) -> Vec<(String, String)> {
    what_the_log_says(events)
        .into_iter()
        .map(|line| {
            (
                line.kind.unwrap_or_default(),
                line.attributes.get(attribute).cloned().unwrap_or_default(),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------

#[test]
fn a_step_beginning_is_one_line_tagged_with_its_step_and_boundary() {
    // Given
    let events = [a_step(Step::Clone, Boundary::Begin)];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(
        log,
        vec![a_line(
            LogStream::Info,
            "Cloning repository",
            START_STEP_TAG,
            &[("step", "clone"), ("boundary", "begin")],
        )]
    );
}

#[test]
fn a_waiting_step_carries_its_detail() {
    // Given
    let events = [a_waiting_step(
        Step::KeyUnlock,
        Boundary::Begin,
        "waiting for the passphrase of ~/.ssh/id_ed25519",
    )];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(
        log,
        vec![a_line(
            LogStream::Info,
            "Unlocking SSH key — waiting for the passphrase of ~/.ssh/id_ed25519",
            START_STEP_TAG,
            &[
                ("step", "key_unlock"),
                ("boundary", "begin"),
                ("detail", "waiting for the passphrase of ~/.ssh/id_ed25519"),
            ],
        )]
    );
}

#[test]
fn clone_progress_is_logged_when_its_stage_changes_and_every_five_percent() {
    // Given — git reports every percent of two stages
    let events = [
        clone_progress("Receiving objects", 1),
        clone_progress("Receiving objects", 3),
        clone_progress("Receiving objects", 5),
        clone_progress("Receiving objects", 7),
        clone_progress("Receiving objects", 11),
        clone_progress("Resolving deltas", 2),
        clone_progress("Resolving deltas", 4),
    ];

    // When
    let logged = kinds_and("percent", &events);

    // Then — the first of each stage, then each line that reaches the next multiple of five
    assert_eq!(
        logged,
        vec![
            (START_CLONE_TAG.to_string(), "1".to_string()),
            (START_CLONE_TAG.to_string(), "5".to_string()),
            (START_CLONE_TAG.to_string(), "11".to_string()),
            (START_CLONE_TAG.to_string(), "2".to_string()),
        ]
    );
}

#[test]
fn a_remote_call_is_logged_when_it_starts_for_each_stderr_line_and_when_it_ends() {
    // Given
    let events = [
        a_call_starting(7, "coder target ada/devbox", "git fetch origin"),
        a_calls_stderr(7, "remote: Enumerating objects: 12"),
        a_call_ended(
            7,
            "coder target ada/devbox",
            "git fetch origin",
            Outcome::Exited,
            0,
            6_800,
        ),
    ];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(
        log,
        vec![
            a_line(
                LogStream::Info,
                "▶ coder target ada/devbox: git fetch origin",
                START_CALL_TAG,
                &[
                    ("call_id", "7"),
                    ("host", "coder target ada/devbox"),
                    ("phase", "started"),
                ],
            ),
            a_line(
                LogStream::Stderr,
                "remote: Enumerating objects: 12",
                START_CALL_TAG,
                &[("call_id", "7"), ("phase", "output")],
            ),
            a_line(
                LogStream::Info,
                "✓ coder target ada/devbox: git fetch origin (6.8 s)",
                START_CALL_TAG,
                &[
                    ("call_id", "7"),
                    ("host", "coder target ada/devbox"),
                    ("phase", "ended"),
                    ("outcome", "exited"),
                    ("exit_code", "0"),
                    ("duration_ms", "6800"),
                ],
            ),
        ]
    );
}

#[test]
fn a_failed_remote_call_names_its_exit_code() {
    // Given
    let events = [a_call_ended(
        3,
        "ssh target devbox",
        "git worktree add",
        Outcome::Exited,
        128,
        1_200,
    )];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(
        log.into_iter().map(|line| line.text).collect::<Vec<_>>(),
        vec!["✗ ssh target devbox: git worktree add — exit 128".to_string()]
    );
}

#[test]
fn a_ready_worktree_names_its_branch_and_checkout() {
    // Given
    let events = [an_event(Event::WorktreeReady(StartWorktreeReady {
        branch: "feature/x".to_string(),
        worktree: "/home/ada/wt/x".to_string(),
        ..Default::default()
    }))];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(
        log,
        vec![a_line(
            LogStream::Info,
            "Worktree feature/x at /home/ada/wt/x",
            START_WORKTREE_TAG,
            &[("branch", "feature/x"), ("worktree", "/home/ada/wt/x")],
        )]
    );
}

#[test]
fn keep_alives_and_attachment_progress_write_no_line() {
    // Given
    let events = [
        an_event(Event::KeepAlive(StartKeepAlive {
            activity: "starting".to_string(),
        })),
        an_event(Event::AttachmentProgress(Default::default())),
    ];

    // When
    let log = what_the_log_says(&events);

    // Then
    assert_eq!(log, Vec::<Said>::new());
}

#[test]
fn the_end_line_names_the_session_a_start_created() {
    // Given
    let ended: Result<StartSessionResponse, Status> = Ok(StartSessionResponse {
        session_id: "01J0SESSION".to_string(),
        ..Default::default()
    });

    // When
    let end = said(start_end_line(&ended));

    // Then
    assert_eq!(
        (end.kind, end.attributes),
        (
            Some(START_END_TAG.to_string()),
            [("state", "succeeded"), ("session_id", "01J0SESSION")]
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect()
        )
    );
}

#[test]
fn the_end_line_of_a_failed_start_carries_its_error() {
    // Given
    let ended: Result<StartSessionResponse, Status> = Err(Status::failed_precondition(
        "the target has no tmux on its PATH",
    ));

    // When
    let end = said(start_end_line(&ended));

    // Then
    assert_eq!(
        (end.kind, end.attributes),
        (
            Some(START_END_TAG.to_string()),
            [
                ("state", "failed"),
                ("error", "the target has no tmux on its PATH"),
                ("code", "failed_precondition"),
            ]
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
        )
    );
}

#[test]
fn the_end_line_of_a_cancelled_start_says_so() {
    // Given
    let ended: Result<StartSessionResponse, Status> =
        Err(Status::cancelled("the start was cancelled"));

    // When
    let end = said(start_end_line(&ended));

    // Then
    assert_eq!(
        end.attributes.get("state").map(String::as_str),
        Some("cancelled")
    );
}

#[test]
fn the_end_line_of_a_branch_conflict_is_failed_with_the_branch_and_suggestion() {
    // Given — the start created nothing: the branch it asked for is another session's
    let ended: Result<StartSessionResponse, Status> = Ok(StartSessionResponse {
        branch_conflict: Some(BranchConflict {
            branch: "feature/x".to_string(),
            owner: Some(tddy_service_interface::proto::types::BranchSession {
                session_id: "01J0OWNER".to_string(),
                ..Default::default()
            }),
            suggested_branch_name: "feature/x-1".to_string(),
        }),
        ..Default::default()
    });

    // When
    let end = said(start_end_line(&ended));

    // Then
    assert_eq!(
        (end.kind, end.attributes),
        (
            Some(START_END_TAG.to_string()),
            [
                ("state", "failed"),
                (
                    "error",
                    "The branch feature/x is already used by session 01J0OWNER"
                ),
                ("branch", "feature/x"),
                ("owner_session_id", "01J0OWNER"),
                ("suggested_branch", "feature/x-1"),
            ]
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
        )
    );
}
