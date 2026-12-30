//! The log's record: what one attention notification becomes on the log, the scope a read or a
//! wait is answered in, and the two answers. Split from `project_notification_log` by its file
//! gate (`docs/dev/changesets/2026-11-30-watch-any-activity.md`), and re-exported from there, so
//! every path that names a record keeps working.

use tddy_daemon_kernel_api::api::session_notification::{
    AgentNotification, QuestionNotice, SessionEndNotice, SessionMessage, SessionNotificationKind,
    SessionNotificationSource,
};
use tddy_tool_engine_api::api::follow::FollowPage;

/// One attention notification, as the log keeps and returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNotificationRecord {
    /// Position in the project's log: 1 for the first record ever, then increasing by one.
    pub seq: u64,
    pub session_id: String,
    /// The session's display label.
    pub label: String,
    pub kind: SessionNotificationKind,
    pub source: SessionNotificationSource,
    /// The operator-facing line.
    pub text: String,
    /// What the agent wrote, for an agent notification (`#home-inbox` 1/8).
    pub agent: Option<AgentNotification>,
    /// What the session asks, with the `request_id` it is answered by (`#home-inbox` 3/8).
    pub question: Option<QuestionNotice>,
    /// How the session's agent ended, for a session-ended record (`#activity-wake` 1/3).
    pub ended: Option<SessionEndNotice>,
    /// The status an activity-status record was raised for (`#activity-wake` 2/3); `None` for
    /// every other source, and for a record written before records carried it.
    pub activity_status: Option<String>,
    /// What one session sent another, for a `message` record (`#activity-wake` 5/5); `None` for
    /// every other source.
    pub message: Option<SessionMessage>,
    /// The tool call that ended, for an `AgentToolCall` record published while a watch asks for
    /// `activity` on its session; `None` for every other source, and for a record written before
    /// records carried it.
    pub activity: Option<tddy_changeset_api::api::agent_activity::ActivityItemNotice>,
    pub at_unix_ms: u64,
    /// The orchestrator that started the session — the `orchestrator_session_id` its changeset
    /// names when the record is appended — or `None` for a session no orchestrator started
    /// (`#orchestrators` 4/11). What a scope's [`ProjectNotificationScope::started_by`] matches.
    pub orchestrator_session_id: Option<String>,
    /// The host the session runs on, for a record another host relayed here (n5, cross-host
    /// watches); `None` for one of this host's own sessions.
    pub daemon_instance_id: Option<String>,
    /// The record's `seq` on [`Self::daemon_instance_id`], for a relayed record.
    pub origin_seq: Option<u64>,
    /// Non-zero only on a **relay gap**: how many of [`Self::daemon_instance_id`]'s records were
    /// evicted there before they could be relayed here. A gap is never an event: the watches count
    /// it as lost, and no reader lists it.
    pub relay_lost: u64,
}

/// Whose records a read or a wait may see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNotificationScope {
    pub project_id: String,
    /// The operating-system user the sessions belong to.
    pub os_user: String,
    /// The caller's own session, whose notifications are never returned.
    pub exclude_session_id: String,
    /// Only the records whose [`ProjectNotificationRecord::orchestrator_session_id`] is this
    /// session: the caller's own children, for `started_by_me` (`#orchestrators` 4/11). `None` for
    /// every session's records.
    pub started_by: Option<String>,
}

/// A read's answer: a page, and how many records the cursor lost to eviction.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationRead {
    pub page: FollowPage<ProjectNotificationRecord>,
    /// Records of the project after the cursor that were evicted before they were read; `0` when
    /// the cursor is within the window. Counted over the project, whoever's records they were.
    pub lost: u64,
}

/// A wait's answer: a page, how many records the cursor lost to eviction, and whether the wait
/// ended by timing out.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationWait {
    pub page: FollowPage<ProjectNotificationRecord>,
    /// As [`NotificationRead::lost`]: a cursor evicted while the caller was not reading is reported,
    /// not silently trimmed.
    pub lost: u64,
    /// The wait returned because its timeout passed with nothing new; the page is then empty and
    /// its `next_cursor` is the cursor to wait from again.
    pub timed_out: bool,
}
