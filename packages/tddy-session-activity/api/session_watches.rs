//! The values of an orchestrator's watches over the sessions it can see (`#activity-wake` 2/3):
//! what a watch asks for and is kept as, what a delivery and a stream call hand over, and why a
//! stream call is refused. The store that keeps and delivers them stays in the implementation.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use async_trait::async_trait;

use serde::{Deserialize, Serialize};
use tddy_daemon_kernel_api::api::session_notification::{
    QuestionNotice, SessionNotification, SessionNotificationSource,
};
use tddy_session_activity_rules::activity_filter::ActivityFilter;

use crate::api::project_notifications::ProjectNotificationRecord;

/// The longest a watch lives without being renewed: 24 hours.
pub const MAX_WATCH_TTL_SECS: u64 = 86_400;
/// How many matched events one delivery carries; the rest wait for the next.
pub const MAX_EVENTS_PER_ANSWER: usize = 50;

/// What a wake does with the delivery it is handed: `Ok` once the owner has it, `Err` to leave the
/// events owed.
pub type WakeDelivery = Box<
    dyn FnOnce(WatchDelivery) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send,
>;

/// The session watches of this host's orchestrators, matched against its notification log.
#[async_trait]
pub trait SessionWatches: Send + Sync {
    /// Keep a watch of `owner` for `ttl`.
    async fn create(
        &self,
        owner: &WatchOwner,
        filter: WatchFilter,
        options: WatchOptions,
        ttl: Duration,
        now_unix_ms: u64,
    ) -> Result<SessionWatch, String>;

    /// `owner`'s watches, with what each owes.
    async fn list(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<ListedWatch>;

    /// Extend `owner`'s watch `watch_id` to `ttl` from now.
    async fn renew(
        &self,
        owner: &WatchOwner,
        watch_id: &str,
        ttl: Duration,
        wake_when_idle: Option<bool>,
        now_unix_ms: u64,
    ) -> Result<SessionWatch, String>;

    /// End `owner`'s watch `watch_id`.
    async fn cancel(&self, owner: &WatchOwner, watch_id: &str) -> Result<(), String>;

    /// Hand `owner` what its watches owe, leaving the watches `left` to their stream.
    async fn take_delivery_leaving(
        &self,
        owner: &WatchOwner,
        now_unix_ms: u64,
        left: &[String],
    ) -> WatchDelivery;

    /// Hand what `owner`'s waking watches owe to `deliver`, keeping it only if that succeeds.
    async fn deliver_wake(
        &self,
        owner: &WatchOwner,
        now_unix_ms: u64,
        deliver: WakeDelivery,
    ) -> Result<bool, String>;

    /// Whether `owner` holds a live watch that wakes it.
    async fn has_live_waking_watches(&self, owner: &WatchOwner, now_unix_ms: u64) -> bool;

    /// The next batch of the watches `watch_ids` for the stream `stream_id`, after it
    /// acknowledges `ack_seq`.
    async fn take_stream_batch_picking(
        &self,
        owner: &WatchOwner,
        stream_id: Option<&str>,
        watch_ids: &[String],
        ack_seq: Option<u64>,
        pick: &StreamPick,
        now_unix_ms: u64,
    ) -> Result<StreamBatch, StreamRefusal>;

    /// Whether some watch of `project_id` asks for activity events.
    async fn has_activity_watch(&self, project_id: &str) -> bool;

    /// Whether some watch asks for the activity events of this session.
    async fn wants_activity(
        &self,
        project_id: &str,
        session_id: &str,
        orchestrator_session_id: Option<&str>,
    ) -> bool;
}

/// One kind of event a watch can ask for, over the log's records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchKind {
    /// A session asks a question: a pending `AskUserQuestion`, or a presenter's elicitation.
    Question,
    /// A session asks permission to run a tool.
    Permission,
    /// A session finished its turn (`Done`).
    TurnFinished,
    /// A session waits for its next prompt (`WaitingForInput` with no question).
    WaitingForInput,
    /// A session's agent wrote its operator (`tddy-tools notify`).
    AgentNotification,
    /// A session's agent ended (`#activity-wake` 1/3).
    Ended,
    /// A session sent a message — to the orchestrator itself or to another session
    /// (`#activity-wake` 5/5). Selected by sender.
    Message,
    /// A commit landed on the project's remote trunk, or a force-push rewrote it (`#orchestra`
    /// 5/9). The orchestrator's own activity: the one kind a watch may ask for on its owner's own
    /// session.
    TrunkCommit,
    /// A work item of the owner's own queue was moved (`#workqueue` 8/14). The owner's own
    /// activity, so a watch may ask for it on its owner's own session — but never for a move the
    /// owner's own agent made.
    WorkQueue,
    /// A pull request the owner subscribes to changed on GitHub. The owner's own
    /// activity: the daemon subscribes a work queue's owner to every PR assigned to one of its
    /// items, and a change — merged, closed, checks settled, reviewed — is announced to that
    /// subscriber alone.
    GithubPr,
    /// One of a session's activity items — a tool call as it starts and as it completes, with its
    /// status, tool name, input and (truncated) result. High-volume: narrowed by an
    /// [`ActivityFilter`].
    Activity,
    /// A split-repo session's codebase host disconnected or connected again. The watched
    /// session's activity, selected like any other kind — and the one a session's own agent is
    /// told through its own self-watch, so it pauses and resumes repository work.
    CodebaseConnection,
    /// A host on the watched session's hosts roster changed (`#host-roster` 8/10) — that session's
    /// own activity.
    Host,
    /// A session's agent left a turn, or came up idle (`#automations` 1/4).
    BecameIdle,
    /// A session's agent started a turn (`#automations` 1/4).
    BecameActive,
    /// The hook-log follower of a target session is not receiving its events, or caught up
    /// again. Matched by **every** watch of that session, whatever kinds it asks for: it says the
    /// events the watch waits for cannot arrive (or arrived late).
    HookRelay,
}

impl WatchKind {
    /// Every kind, in the order the tools list them.
    pub const ALL: [WatchKind; 16] = [
        WatchKind::Question,
        WatchKind::Permission,
        WatchKind::TurnFinished,
        WatchKind::WaitingForInput,
        WatchKind::AgentNotification,
        WatchKind::Ended,
        WatchKind::Message,
        WatchKind::TrunkCommit,
        WatchKind::WorkQueue,
        WatchKind::GithubPr,
        WatchKind::Activity,
        WatchKind::CodebaseConnection,
        WatchKind::Host,
        WatchKind::BecameIdle,
        WatchKind::BecameActive,
        WatchKind::HookRelay,
    ];

    /// The kind's name, as the tools take it.
    pub fn as_str(self) -> &'static str {
        match self {
            WatchKind::Question => "question",
            WatchKind::Permission => "permission",
            WatchKind::TurnFinished => "turn_finished",
            WatchKind::WaitingForInput => "waiting_for_input",
            WatchKind::AgentNotification => "agent_notification",
            WatchKind::Ended => "ended",
            WatchKind::Message => "message",
            WatchKind::TrunkCommit => "trunk_commit",
            WatchKind::WorkQueue => "work_queue",
            WatchKind::GithubPr => "github_pr",
            WatchKind::Activity => "activity",
            WatchKind::CodebaseConnection => "codebase_connection",
            WatchKind::Host => "host",
            WatchKind::BecameIdle => "became_idle",
            WatchKind::BecameActive => "became_active",
            WatchKind::HookRelay => "hook_relay",
        }
    }

    /// The kind named `name`, or `None` for a name no kind has.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// The kind `record` is, or `None` for a record no watch can ask for — among them an
    /// activity-status record carrying a question, which is the same prompt its
    /// `pending_question` record already announced.
    pub fn of(record: &ProjectNotificationRecord) -> Option<Self> {
        Self::of_parts(
            record.source,
            record.question.as_ref(),
            record.activity_status.as_deref(),
        )
    }

    /// The kind the record `notification` becomes on the project log is, as [`Self::of`] answers
    /// for that record.
    pub fn of_notification(notification: &SessionNotification) -> Option<Self> {
        Self::of_parts(
            notification.source,
            notification.question.as_ref(),
            notification.activity_status.as_deref(),
        )
    }

    fn of_parts(
        source: SessionNotificationSource,
        question: Option<&QuestionNotice>,
        activity_status: Option<&str>,
    ) -> Option<Self> {
        match source {
            SessionNotificationSource::SessionEnded => Some(Self::Ended),
            // Which watch a session waiting on its owner's key passphrase wakes is decided where an
            // orchestrator first has to see it (`#key-unlock` 7/7); until then no watch matches it.
            SessionNotificationSource::PendingPassphrase => None,
            SessionNotificationSource::Agent => Some(Self::AgentNotification),
            SessionNotificationSource::Presenter => Some(Self::Question),
            SessionNotificationSource::PendingQuestion => match question.map(|q| q.kind.as_str()) {
                Some("permission") => Some(Self::Permission),
                _ => Some(Self::Question),
            },
            SessionNotificationSource::ActivityStatus => {
                if question.is_some() {
                    return None;
                }
                match activity_status {
                    Some("Done") => Some(Self::TurnFinished),
                    Some("WaitingForInput") => Some(Self::WaitingForInput),
                    _ => None,
                }
            }
            SessionNotificationSource::AgentToolCall => Some(Self::Activity),
            SessionNotificationSource::Message => Some(Self::Message),
            SessionNotificationSource::TrunkCommit => Some(Self::TrunkCommit),
            SessionNotificationSource::WorkQueue => Some(Self::WorkQueue),
            SessionNotificationSource::GithubPr => Some(Self::GithubPr),
            SessionNotificationSource::CodebaseConnection => Some(Self::CodebaseConnection),
            SessionNotificationSource::Host => Some(Self::Host),
            SessionNotificationSource::BecameIdle => Some(Self::BecameIdle),
            SessionNotificationSource::BecameActive => Some(Self::BecameActive),
            SessionNotificationSource::HookRelay => Some(Self::HookRelay),
            // No watch kind asks for a capture: it is for the operator (`#hard-stop` 2/5).
            SessionNotificationSource::AgentCaptured => None,
        }
    }
}

/// Which records a watch matches: those of `session_ids`, or — with `started_by_me` — of the
/// sessions its owner started; and of `kinds` only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchFilter {
    pub session_ids: Vec<String>,
    pub started_by_me: bool,
    pub kinds: Vec<WatchKind>,
    /// The `activity` filter, narrowing the watch's activity events to the calls it names;
    /// `None` for a watch that narrows by nothing. Absent from a file written before watches
    /// carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<ActivityFilter>,
}

impl WatchFilter {
    /// The inbox watch of `session_id`: the messages addressed to it. The one watch a session that
    /// is not an orchestrator may hold.
    pub fn inbox_of(session_id: &str) -> Self {
        Self {
            session_ids: vec![session_id.to_string()],
            started_by_me: false,
            kinds: vec![WatchKind::Message],
            activity: None,
        }
    }

    /// Whether this filter is [`Self::inbox_of`] `session_id`.
    pub fn is_inbox_of(&self, session_id: &str) -> bool {
        *self == Self::inbox_of(session_id)
    }
}

/// Whose watch it is: an orchestrator session of a project, and the OS user it runs as.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WatchOwner {
    pub project_id: String,
    pub session_id: String,
    pub os_user: String,
}

/// How a watch delivers, besides what it matches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WatchOptions {
    /// Whether an idle orchestrator is sent a `[tddy watch]` turn carrying what this watch matched.
    /// Off by default: the events wait for the orchestrator to collect them — through
    /// `WaitSessionWatchEvents`, a monitor, or the next tool answer.
    pub wake_when_idle: bool,
}

/// One watch, as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWatch {
    pub watch_id: String,
    pub owner: WatchOwner,
    pub filter: WatchFilter,
    pub created_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    /// The `seq` of the last log record this watch has delivered past.
    pub position: u64,
    /// The `seq` the log had when the watch was created: its endings are looked for after it,
    /// however far delivery has since advanced `position`.
    #[serde(default)]
    pub created_seq: u64,
    /// Whether this watch's events are delivered to its idle orchestrator as a turn
    /// ([`WatchOptions::wake_when_idle`]). A watch kept before the option existed does not wake.
    #[serde(default)]
    pub wake_when_idle: bool,
    /// The `seq`s past [`Self::position`] already handed and acknowledged: what a stream call that
    /// picked a subset of the matched records acknowledged, while an earlier record it did not
    /// pick holds the position back. Never handed again; pruned as the position passes them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub acked_above: BTreeSet<u64>,
}

/// One live watch as `ListSessionWatches` shows it: the watch, and how many matched events wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedWatch {
    pub watch: SessionWatch,
    pub waiting: usize,
}

/// Why a watch ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchEndReason {
    /// Its time to live passed.
    Expired,
    /// Its orchestrator's agent ended.
    OrchestratorEnded,
    /// Every session it names ended.
    SessionsEnded,
}

/// A watch that ended, reported once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchEnd {
    pub watch_id: String,
    pub reason: WatchEndReason,
}

/// What one delivery hands an orchestrator.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchDelivery {
    /// The records its watches matched, oldest first, each once; at most
    /// [`MAX_EVENTS_PER_ANSWER`].
    pub events: Vec<ProjectNotificationRecord>,
    /// Matched records the log evicted before they could be delivered, and records another host
    /// evicted before it could relay them here (relay gaps, n5).
    pub lost: u64,
    /// The watches that ended since the last delivery.
    pub ended: Vec<WatchEnd>,
}

impl WatchDelivery {
    /// Whether there is nothing to hand over.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && self.lost == 0 && self.ended.is_empty()
    }
}

/// What one stream call picks from what its watches matched: at most `max_events` records, of
/// `kinds` (every kind when empty), of `session_ids` (every session when empty), and — for the
/// `activity` events — of the `activity` filter the call narrowed its watches' with (nothing when
/// `None`: the watches' own filters are the pick's). What it does not
/// pick stays pending for a later call — it is neither handed nor acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamPick {
    pub kinds: Vec<WatchKind>,
    pub session_ids: Vec<String>,
    pub max_events: usize,
    /// The activity filter this call narrows its watches' with, intersected with theirs at the
    /// match; `None` narrows nothing.
    pub activity: Option<ActivityFilter>,
}

impl Default for StreamPick {
    /// Everything the watches matched, up to [`MAX_EVENTS_PER_ANSWER`].
    fn default() -> Self {
        Self {
            kinds: Vec::new(),
            session_ids: Vec::new(),
            max_events: MAX_EVENTS_PER_ANSWER,
            activity: None,
        }
    }
}

/// Why a stream call was refused. Nothing moves on a refusal: no position, no lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamRefusal {
    /// The call named no watch.
    NoWatchNamed,
    /// A named watch is not a live watch of the caller: another orchestrator's, unknown, or ended.
    NotYourLiveWatch { watch_id: String },
    /// This stream's wait was replaced: a newer wait of the same owner took a watch it held —
    /// the monitor was resumed elsewhere (`--watch`). The held call answers `stopped` with this
    /// cause rather than refusing.
    Replaced { by_wait_id: String },
    /// `ack_seq` is past what this stream was handed.
    AckPastHanded { ack_seq: u64, handed: u64 },
    /// `stream_id` names no stream holding the named watches.
    UnknownStream { stream_id: String },
}

impl std::fmt::Display for StreamRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StreamRefusal::NoWatchNamed => write!(
                f,
                "name at least one watch_id: the watch_id CreateSessionWatch or ListSessionWatches returned"
            ),
            StreamRefusal::NotYourLiveWatch { watch_id } => write!(
                f,
                "no live watch {watch_id} of yours: list your watches with ListSessionWatches"
            ),
            StreamRefusal::Replaced { by_wait_id } => write!(
                f,
                "wait {by_wait_id} took these watches over: this stream's wait ended replaced — list your waits with ListSessionWaits"
            ),
            StreamRefusal::AckPastHanded { ack_seq, handed } => write!(
                f,
                "ack_seq {ack_seq} is past what this stream was handed ({handed}): acknowledge the next_ack_seq an answer returned"
            ),
            StreamRefusal::UnknownStream { stream_id } => write!(
                f,
                "no wait {stream_id} of yours holds these watches: call without stream_id to start one, or list your waits with ListSessionWaits"
            ),
        }
    }
}

/// One record a stream is handed, with the streamed watches that matched it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedEvent {
    pub record: ProjectNotificationRecord,
    /// The ids of the streamed watches that matched the record, in the order the call named them.
    pub watch_ids: Vec<String>,
}

/// What one stream call hands its stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamBatch {
    /// The stream now holding the lease on the named watches: the id the stream's first call was
    /// given, which each later call presents.
    pub stream_id: String,
    /// The records the named watches matched after the acknowledged position, oldest first, each
    /// once; at most [`MAX_EVENTS_PER_ANSWER`]. Not yet acknowledged: the next call that does
    /// not acknowledge them is handed them again.
    pub events: Vec<StreamedEvent>,
    /// Matched records the log evicted before they could be handed.
    pub lost: u64,
    /// The named watches that ended, reported once.
    pub ended: Vec<WatchEnd>,
    /// The `ack_seq` the next call presents once these events are printed: the newest handed
    /// `seq`, or the acknowledged position when nothing was handed.
    pub next_ack_seq: u64,
}
