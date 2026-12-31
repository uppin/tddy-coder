//! The project notification log's values: what one attention notification becomes on the log, the
//! scope a read or a wait is answered in, the two answers, what another host relays, and the JSON
//! form of a record. The log itself stays in the implementation's `project_notification_log`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

use crate::api::notification_relay::{NotificationRelaying, RelayPorts};

use tddy_daemon_kernel_api::api::session_notification::{
    AgentNotification, QuestionNotice, SessionEndNotice, SessionMessage, SessionNotification,
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_tool_engine_api::api::follow::FollowPage;

use crate::api::project_notifications::dto::RecordDto;

pub mod dto;

/// How many records a project's log keeps; older ones are evicted and counted.
pub const PROJECT_NOTIFICATION_CAPACITY: usize = 1_000;

/// Resolves an OS user to the sessions directory its sessions live in, to read a notifying
/// session's project from its metadata. `None` for a user that does not resolve.
pub type SessionsBaseFor = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// This host's project notification log, as the daemon's tools and relay use it.
#[async_trait]
pub trait ProjectNotifications: Send + Sync {
    /// Up to `limit` records of `scope` after `cursor`, oldest first, without waiting. An empty
    /// `cursor` returns the newest page.
    fn read(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        limit: Option<usize>,
    ) -> Result<NotificationRead, String>;

    /// The records of `scope` after `cursor`, holding the call until one arrives or `timeout`
    /// passes. An empty `cursor` waits for the next new record.
    async fn wait(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        timeout: Duration,
    ) -> Result<NotificationWait, String>;

    /// The newest `seq` of `project_id`'s log.
    fn head_seq(&self, project_id: &str) -> u64;

    /// Append what another host relayed, leaving out what the log already holds.
    fn append_relayed(&self, batch: RelayedBatch) -> anyhow::Result<RelayedAppend>;

    /// Record that the follow of `follow`'s session could not be made on its codebase host, for
    /// `reason`. A refusal the log already holds, with no success since, is not recorded again.
    fn record_unreachable_follow(
        &self,
        project_id: &str,
        follow: &CodebaseHostSubscription,
        reason: &str,
        now_unix_ms: u64,
    ) -> anyhow::Result<()>;

    /// Record that `follow`'s codebase host answered again, where the log holds a refusal of it.
    fn record_follow_recovery(
        &self,
        project_id: &str,
        follow: &CodebaseHostSubscription,
        now_unix_ms: u64,
    ) -> anyhow::Result<()>;

    /// The relay of this log's records over `ports`, its state kept under `state_dir`. An
    /// unreadable state file is an error.
    fn open_relay(
        self: Arc<Self>,
        ports: Arc<dyn RelayPorts>,
        state_dir: &Path,
    ) -> anyhow::Result<Arc<dyn NotificationRelaying>>;
}

/// What another host relayed for one project and one OS user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayedBatch {
    /// The host the records' sessions run on.
    pub origin: String,
    pub project_id: String,
    /// This host's OS user the records belong to.
    pub os_user: String,
    /// The records as the origin holds them, oldest first: each `seq` is the origin's.
    pub records: Vec<ProjectNotificationRecord>,
    /// How many of the origin's records for this host it evicted before relaying them.
    pub lost: u64,
    /// The highest origin `seq` the batch covers.
    pub through_seq: u64,
}

/// What appending a batch did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayedAppend {
    /// The highest origin `seq` the project now holds for the batch's origin: what is acknowledged.
    pub received_through: u64,
    /// The records appended, as this host now holds them; the ones already held are left out.
    pub appended: Vec<ProjectNotificationRecord>,
}

/// A record as the answers of the two tools spell it.
pub fn record_json(
    record: &ProjectNotificationRecord,
) -> Result<serde_json::Value, serde_json::Error> {
    serde_json::to_value(RecordDto::from(record))
}

/// [`record_json`], naming `this_host` as the host the record's session runs on when another host
/// did not relay it here: every record an orchestrator is handed names its session's host (n5).
pub fn record_json_on(
    record: &ProjectNotificationRecord,
    this_host: &str,
) -> Result<serde_json::Value, serde_json::Error> {
    let mut json = record_json(record)?;
    if let Some(object) = json.as_object_mut() {
        object
            .entry("daemon_instance_id")
            .or_insert_with(|| serde_json::Value::String(this_host.to_string()));
    }
    Ok(json)
}

/// A record from the JSON [`record_json`] spells it — how a record relayed from another host
/// arrives (n5).
pub fn record_from_json(json: &str) -> Result<ProjectNotificationRecord, serde_json::Error> {
    serde_json::from_str::<RecordDto>(json).map(ProjectNotificationRecord::from)
}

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

impl ProjectNotificationRecord {
    /// Whether a project's log keeps `notification` as a record — and so whether a consumer of the
    /// log's records (`#automations` 3/4) is to be told of it.
    pub fn is_kept_of(notification: &SessionNotification) -> bool {
        // A trunk commit, a queue move, a PR change or an idle/active transition is activity, but kept: its owner's self-watch
        // reads it here. So is a tool call's end while a watch asks for `activity` on its session
        // — the only tool-call notification a log records, and only while something watches.
        notification.kind == SessionNotificationKind::AttentionRequired
            || matches!(
                notification.source,
                SessionNotificationSource::TrunkCommit
                    | SessionNotificationSource::WorkQueue
                    | SessionNotificationSource::GithubPr
                    // An idle/active transition is a watch kind of its own (`#automations` 1/4).
                    | SessionNotificationSource::BecameIdle
                    | SessionNotificationSource::BecameActive
            )
            || (notification.source == SessionNotificationSource::AgentToolCall
                && notification.activity.is_some())
    }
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
