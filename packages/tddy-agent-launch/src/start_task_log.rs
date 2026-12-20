//! A start's task log: what a streamed session start writes to the line log of the task it runs as.
//!
//! Every progress event the start streams becomes at most one human line, each tagged
//! ([`LogTag`]) so a reader — the session's Progress tab, the session list's latest line — can tell
//! steps, clone progress, remote calls, the cut worktree and the end apart without parsing text.
//! Keep-alives and attachment progress write nothing; clone progress is thinned to stage changes and
//! 5 % steps. The start ends with one [`START_END_TAG`] line.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md

use tddy_rpc::Status;
use tddy_service::proto::session::{StartSessionEvent, StartSessionResponse};
use tddy_task::{LogStream, LogTag};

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
    // TODO(task-log): the last clone stage and percent written.
}

impl StartLogRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The lines `event` writes, in order; none for an event that tells no progress.
    pub fn lines_for(&mut self, event: &StartSessionEvent) -> Vec<StartLogLine> {
        // TODO(task-log): implement
        let _ = event;
        Vec::new()
    }
}

/// The last line of a start's log: how it ended.
pub fn start_end_line(ended: &Result<StartSessionResponse, Status>) -> StartLogLine {
    // TODO(task-log): implement
    let _ = ended;
    StartLogLine {
        stream: LogStream::Info,
        text: String::new(),
        tag: None,
    }
}
