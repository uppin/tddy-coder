//! A start's task log: what a streamed session start writes to the line log of the task it runs as.
//!
//! Every progress event the start streams becomes at most one human line, each tagged
//! ([`LogTag`]) so a reader — the session's Progress tab, the session list's latest line — can tell
//! steps, clone progress, remote calls, the cut worktree and the end apart without parsing text.
//! Keep-alives and attachment progress write nothing; clone progress is thinned to stage changes and
//! 5 % steps. The start ends with one [`START_END_TAG`] line.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md

use std::collections::BTreeMap;

use tddy_rpc::{Code, Status};
use tddy_service_interface::proto::session::start_phase::{Boundary, Step};
use tddy_service_interface::proto::session::start_remote_call::Outcome;
use tddy_service_interface::proto::session::start_remote_call_activity::Activity;
use tddy_service_interface::proto::session::start_session_event::Event;
use tddy_service_interface::proto::session::{StartSessionEvent, StartSessionResponse};
use tddy_task_handle::task_log::{LogStream, LogTag};

/// A step of the start began or ended: `step`, `boundary` (`begin`|`end`), `detail` when waiting.
pub const START_STEP_TAG: &str = "start.step";
/// The clone's progress: `stage`, `percent`.
pub const START_CLONE_TAG: &str = "start.clone";
/// A remote call: `call_id`, `host`, `phase` (`started`|`output`|`ended`), and when ended `outcome`,
/// `exit_code` (exited only) and `duration_ms`.
pub const START_CALL_TAG: &str = "start.call";
/// The worktree was cut: `branch`, `worktree`.
pub const START_WORKTREE_TAG: &str = "start.worktree";
/// The start ended: `state` (`succeeded`|`failed`|`cancelled`), `session_id`, `error`, `code`, and
/// for a branch conflict `branch`, `owner_session_id`, `suggested_branch`.
pub const START_END_TAG: &str = "start.end";

/// The OS user who asked for the start.
pub const START_LABEL_OS_USER: &str = "os_user";
/// The project the start runs in.
pub const START_LABEL_PROJECT_ID: &str = "project_id";
/// The session type (`claude-cli`, `codex-cli`, …).
pub const START_LABEL_SESSION_TYPE: &str = "session_type";
/// The agent the request names, when it names one.
pub const START_LABEL_AGENT: &str = "agent";
/// The session's display name, when the request gives one.
pub const START_LABEL_DISPLAY_NAME: &str = "display_name";
/// The target the agent runs on, when the request names one.
pub const START_LABEL_TARGET: &str = "target";
/// The orchestrator that started this session, when one did.
pub const START_LABEL_ORCHESTRATOR_SESSION_ID: &str = "orchestrator_session_id";

/// One line a start writes to its task's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartLogLine {
    pub stream: LogStream,
    pub text: String,
    pub tag: Option<LogTag>,
}

/// Turns a start's streamed events into log lines; holds what it needs to thin clone progress.
#[derive(Debug, Default)]
pub struct StartLogRenderer {
    /// The clone stage last written, and the 5 % bucket its percent fell in: a progress event
    /// writes only when the stage changes or the percent reaches the next multiple of five.
    last_clone_stage: Option<String>,
    last_clone_bucket: Option<u32>,
}

impl StartLogRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The lines `event` writes, in order; none for an event that tells no progress.
    pub fn lines_for(&mut self, event: &StartSessionEvent) -> Vec<StartLogLine> {
        let Some(event) = &event.event else {
            return Vec::new();
        };
        match event {
            Event::Phase(phase) => step_line(phase).into_iter().collect(),
            Event::CloneProgress(progress) => self.clone_line(progress).into_iter().collect(),
            Event::RemoteCallActivity(activity) => {
                call_activity_line(activity).into_iter().collect()
            }
            Event::RemoteCall(call) => vec![call_ended_line(call)],
            Event::WorktreeReady(ready) => vec![StartLogLine {
                stream: LogStream::Info,
                text: format!("Worktree {} at {}", ready.branch, ready.worktree),
                tag: Some(tag(
                    START_WORKTREE_TAG,
                    &[("branch", &ready.branch), ("worktree", &ready.worktree)],
                )),
            }],
            // A keep-alive, attachment progress, the task's own name and the result itself tell
            // no progress the log needs: the end line says how the start ended.
            Event::KeepAlive(_)
            | Event::AttachmentProgress(_)
            | Event::Started(_)
            | Event::Result(_) => Vec::new(),
        }
    }

    fn clone_line(
        &mut self,
        progress: &tddy_service_interface::proto::session::CloneProgress,
    ) -> Option<StartLogLine> {
        let bucket = progress.percent / 5;
        let stage_changed = self.last_clone_stage.as_deref() != Some(progress.stage.as_str());
        let reached_next_five = self.last_clone_bucket != Some(bucket);
        if !stage_changed && !reached_next_five {
            return None;
        }
        self.last_clone_stage = Some(progress.stage.clone());
        self.last_clone_bucket = Some(bucket);
        Some(StartLogLine {
            stream: LogStream::Info,
            text: format!("{} {}%", progress.stage, progress.percent),
            tag: Some(tag(
                START_CLONE_TAG,
                &[
                    ("stage", &progress.stage),
                    ("percent", &progress.percent.to_string()),
                ],
            )),
        })
    }
}

fn tag(kind: &str, attributes: &[(&str, &str)]) -> LogTag {
    LogTag {
        kind: kind.to_string(),
        attributes: attributes
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// A step's snake_case name (its tag's `step`) and the label a person reads, matching the web's
/// `STEP_ROWS`; `None` for a step the start never names.
fn step_name_and_label(step: Step) -> Option<(&'static str, &'static str)> {
    match step {
        Step::Clone => Some(("clone", "Cloning repository")),
        Step::Worktree => Some(("worktree", "Worktree")),
        Step::SemanticIndex => Some(("semantic_index", "Semantic index")),
        Step::Agent => Some(("agent", "Agent")),
        Step::KeyUnlock => Some(("key_unlock", "Unlocking SSH key")),
        Step::VaultUnlock => Some(("vault_unlock", "Unlocking credential vault")),
        Step::Reattach => Some(("reattach", "Reattaching")),
        Step::SessionFiles => Some(("session_files", "Session files")),
        Step::Unspecified => None,
    }
}

fn step_line(phase: &tddy_service_interface::proto::session::StartPhase) -> Option<StartLogLine> {
    let (step, label) = step_name_and_label(Step::try_from(phase.step).ok()?)?;
    let boundary = match Boundary::try_from(phase.boundary).ok()? {
        Boundary::Begin => "begin",
        Boundary::End => "end",
        Boundary::Unspecified => return None,
    };
    let mut attributes = vec![("step", step), ("boundary", boundary)];
    if !phase.detail.is_empty() {
        attributes.push(("detail", phase.detail.as_str()));
    }
    let text = if boundary == "end" {
        format!("{label} — done")
    } else if phase.detail.is_empty() {
        label.to_string()
    } else {
        format!("{label} — {}", phase.detail)
    };
    Some(StartLogLine {
        stream: LogStream::Info,
        text,
        tag: Some(tag(START_STEP_TAG, &attributes)),
    })
}

fn call_activity_line(
    activity: &tddy_service_interface::proto::session::StartRemoteCallActivity,
) -> Option<StartLogLine> {
    match &activity.activity {
        Some(Activity::Started(started)) => Some(StartLogLine {
            stream: LogStream::Info,
            text: format!("▶ {}: {}", started.host, started.command),
            tag: Some(tag(
                START_CALL_TAG,
                &[
                    ("call_id", &activity.call_id.to_string()),
                    ("host", &started.host),
                    ("phase", "started"),
                ],
            )),
        }),
        Some(Activity::StderrLine(line)) => Some(StartLogLine {
            stream: LogStream::Stderr,
            text: line.clone(),
            tag: Some(tag(
                START_CALL_TAG,
                &[
                    ("call_id", &activity.call_id.to_string()),
                    ("phase", "output"),
                ],
            )),
        }),
        None => None,
    }
}

fn call_ended_line(call: &tddy_service_interface::proto::session::StartRemoteCall) -> StartLogLine {
    let outcome = Outcome::try_from(call.outcome).unwrap_or(Outcome::Unspecified);
    let (outcome_name, text) = match outcome {
        Outcome::Exited if call.exit_code == 0 => (
            "exited",
            format!(
                "✓ {}: {} ({:.1} s)",
                call.host,
                call.command,
                call.duration_ms as f64 / 1_000.0
            ),
        ),
        Outcome::Exited => (
            "exited",
            format!(
                "✗ {}: {} — exit {}",
                call.host, call.command, call.exit_code
            ),
        ),
        Outcome::TimedOut => (
            "timed_out",
            format!("✗ {}: {} — timed out", call.host, call.command),
        ),
        Outcome::Unreachable => (
            "unreachable",
            format!("✗ {}: {} — unreachable", call.host, call.command),
        ),
        Outcome::Attached => (
            "attached",
            format!(
                "✓ {}: {} ({:.1} s)",
                call.host,
                call.command,
                call.duration_ms as f64 / 1_000.0
            ),
        ),
        Outcome::Unspecified => ("unspecified", format!("✗ {}: {}", call.host, call.command)),
    };
    let mut attributes = vec![
        ("call_id", call.call_id.to_string()),
        ("host", call.host.clone()),
        ("phase", "ended".to_string()),
        ("outcome", outcome_name.to_string()),
    ];
    if outcome == Outcome::Exited {
        attributes.push(("exit_code", call.exit_code.to_string()));
    }
    attributes.push(("duration_ms", call.duration_ms.to_string()));
    let attributes: Vec<(&str, &str)> = attributes
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    StartLogLine {
        stream: LogStream::Info,
        text,
        tag: Some(tag(START_CALL_TAG, &attributes)),
    }
}

/// A status code's snake_case name, as the end line's `code` carries it.
fn code_name(code: Code) -> &'static str {
    match code {
        Code::Ok => "ok",
        Code::Cancelled => "cancelled",
        Code::Unknown => "unknown",
        Code::InvalidArgument => "invalid_argument",
        Code::DeadlineExceeded => "deadline_exceeded",
        Code::NotFound => "not_found",
        Code::AlreadyExists => "already_exists",
        Code::PermissionDenied => "permission_denied",
        Code::ResourceExhausted => "resource_exhausted",
        Code::FailedPrecondition => "failed_precondition",
        Code::Aborted => "aborted",
        Code::OutOfRange => "out_of_range",
        Code::Unimplemented => "unimplemented",
        Code::Internal => "internal",
        Code::Unavailable => "unavailable",
        Code::DataLoss => "data_loss",
        Code::Unauthenticated => "unauthenticated",
    }
}

fn end_line(text: String, attributes: &[(&str, &str)]) -> StartLogLine {
    StartLogLine {
        stream: LogStream::Info,
        text,
        tag: Some(tag(START_END_TAG, attributes)),
    }
}

/// The last line of a start's log: how it ended.
pub fn start_end_line(ended: &Result<StartSessionResponse, Status>) -> StartLogLine {
    match ended {
        Ok(response) => match &response.branch_conflict {
            // The start created nothing: the branch it asked for is another session's.
            Some(conflict) => {
                let owner = conflict
                    .owner
                    .as_ref()
                    .map(|owner| owner.session_id.as_str())
                    .unwrap_or_default();
                let error = format!(
                    "The branch {} is already used by session {owner}",
                    conflict.branch
                );
                end_line(
                    format!("Start failed: {error}"),
                    &[
                        ("state", "failed"),
                        ("error", &error),
                        ("branch", &conflict.branch),
                        ("owner_session_id", owner),
                        ("suggested_branch", &conflict.suggested_branch_name),
                    ],
                )
            }
            None => end_line(
                format!("Session {} ready", response.session_id),
                &[("state", "succeeded"), ("session_id", &response.session_id)],
            ),
        },
        Err(status) if status.code == Code::Cancelled => {
            end_line("Start cancelled".to_string(), &[("state", "cancelled")])
        }
        Err(status) => end_line(
            format!("Start failed: {}", status.message),
            &[
                ("state", "failed"),
                ("error", &status.message),
                ("code", code_name(status.code)),
            ],
        ),
    }
}
