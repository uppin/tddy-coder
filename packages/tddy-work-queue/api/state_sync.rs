//! The one write path for the state tddy keeps on a work item (`#queue-truth` 1/12): its
//! [signals](tddy_changeset_format::changeset::ItemSignal), the queue's change log, and the
//! `work_queue` activity each change is announced with.
//!
//! Every daemon source — a session's lifecycle here, and later pull requests, limits, worktrees,
//! trunk and reports — writes through [`QueueStateSync`]; none writes the record itself. What is
//! announced, and to whom, is decided here and handed to a [`QueueActivitySink`] the daemon fills.

use async_trait::async_trait;
use tddy_changeset_format::changeset::QueueChange;
use tddy_work_queue_rules::item_signals::{SessionLifecycle, SignalWrite};
use tddy_work_queue_rules::sync_wire::{ItemSignalsCall, SignalWriteCall};

/// The work item a session works on: the queue (named by its owner session) and the item in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionItemRef {
    /// The session that owns the queue.
    pub queue_owner_session_id: String,
    pub item_id: String,
}

/// Why a write through the door was not applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateSyncError {
    /// The owner session holds no queue on this host.
    NoQueue { queue_owner_session_id: String },
    /// The writes were refused; nothing was written.
    Refused(String),
    /// The store failed.
    Store(String),
}

impl std::fmt::Display for StateSyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoQueue {
                queue_owner_session_id,
            } => write!(
                f,
                "session {queue_owner_session_id} owns no work queue on this host"
            ),
            Self::Refused(reason) => write!(f, "refused: {reason}"),
            Self::Store(reason) => write!(f, "work queue store: {reason}"),
        }
    }
}

impl std::error::Error for StateSyncError {}

/// The door every daemon source writes an item's signals through.
#[async_trait]
pub trait QueueStateSync: Send + Sync {
    /// Apply `writes` to `item`'s signals as `source`, and answer the changes written — empty when
    /// the item already stood so, in which case nothing was written and nothing announced.
    async fn apply(
        &self,
        item: &SessionItemRef,
        writes: &[SignalWrite],
        source: &str,
    ) -> Result<Vec<QueueChange>, StateSyncError>;
}

/// One change announced to a queue's owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueActivity {
    /// The owner session the activity is raised on.
    pub queue_owner_session_id: String,
    /// One line naming the item, the signal, what it became and the queue revision.
    pub text: String,
    /// Whether it should wake the owner (attention) rather than only be recorded (activity).
    pub wakes_the_owner: bool,
    pub change: QueueChange,
}

/// Where the door announces a change; the daemon raises it as a `work_queue` session notification.
/// Announcing never fails the write: a delivery error is the sink's to log.
#[async_trait]
pub trait QueueActivitySink: Send + Sync {
    async fn announce(&self, activity: QueueActivity);
}

/// Which work item a session works on, from its participant metadata; `None` for a session of no
/// item.
pub trait SessionItemResolver: Send + Sync {
    fn item_of(&self, session_id: &str) -> Option<SessionItemRef>;
}

/// Records a session's lifecycle on the work item it works on — the source of the
/// `session.lifecycle` signal. The daemon's session-notification subscriber feeds it, so that
/// subscriber names this port and never the implementation behind the door.
#[async_trait]
pub trait SessionLifecycleRecorder: Send + Sync {
    /// Record `lifecycle` for `session_id`'s item; a session of no item changes nothing.
    async fn on_lifecycle(
        &self,
        session_id: &str,
        lifecycle: &SessionLifecycle,
    ) -> Result<(), StateSyncError>;
}

// ── `#queue-truth` 4/12: item state for a queue on another daemon ─────────────────────────────

/// A work item whose queue may be held by another daemon: the item, and the daemon holding its
/// queue — empty for this daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedItemRef {
    pub item: SessionItemRef,
    pub queue_daemon_instance_id: String,
}

/// One batch of signal writes sent to the daemon that holds the queue. `sequence` rises by one per
/// batch an origin sends; the queue's host applies each (origin, sequence) once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteItemSignals {
    pub item: SessionItemRef,
    pub writes: Vec<SignalWrite>,
    pub source: String,
    pub origin_daemon_instance_id: String,
    pub sequence: u64,
}

impl RemoteItemSignals {
    /// The batch as the call that carries it to the queue's host, for `github_user`'s queue.
    pub fn to_call(&self, github_user: &str) -> ItemSignalsCall {
        ItemSignalsCall {
            github_user: github_user.to_string(),
            queue_owner_session_id: self.item.queue_owner_session_id.clone(),
            item_id: self.item.item_id.clone(),
            source: self.source.clone(),
            origin_daemon_instance_id: self.origin_daemon_instance_id.clone(),
            sequence: self.sequence,
            writes: self.writes.iter().map(SignalWriteCall::from).collect(),
        }
    }

    /// The batch a call carries.
    pub fn from_call(call: ItemSignalsCall) -> Self {
        Self {
            item: SessionItemRef {
                queue_owner_session_id: call.queue_owner_session_id,
                item_id: call.item_id,
            },
            writes: call.writes.into_iter().map(SignalWrite::from).collect(),
            source: call.source,
            origin_daemon_instance_id: call.origin_daemon_instance_id,
            sequence: call.sequence,
        }
    }
}

/// Why the queue's host did not take a batch; the batch stays in the outbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteError(pub String);

/// The direct call to the daemon holding a queue (`WorkQueueSyncService.ApplyItemSignals` in the
/// daemon) — never the notification relay, never a hook-log follower.
#[async_trait]
pub trait QueueHostRoute: Send + Sync {
    /// Deliver `batch` to `queue_daemon_instance_id`; `Ok` once that host applied it.
    async fn deliver(
        &self,
        queue_daemon_instance_id: &str,
        batch: &RemoteItemSignals,
    ) -> Result<(), RouteError>;
}

/// What the operator is told about a route to a queue's host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteAnnouncement {
    /// Deliveries to `queue_daemon_instance_id` have failed since `since_unix_ms`.
    Failing {
        queue_daemon_instance_id: String,
        since_unix_ms: u64,
        reason: String,
    },
    /// Deliveries to `queue_daemon_instance_id` go through again.
    Recovered { queue_daemon_instance_id: String },
}

/// Where a route's failure and recovery are announced; the daemon raises them as operator
/// notifications.
#[async_trait]
pub trait RouteAnnouncer: Send + Sync {
    async fn announce(&self, announcement: RouteAnnouncement);

    /// [`Self::announce`], with the items whose writes are waiting for the route — what an operator
    /// notification names. An announcer with nothing to do with them announces as before.
    async fn announce_waiting(
        &self,
        announcement: RouteAnnouncement,
        _waiting: Vec<SessionItemRef>,
    ) {
        self.announce(announcement).await;
    }
}

/// Which work item a session works on, and which daemon holds its queue; `None` for a session of
/// no item.
pub trait RoutedItemResolver: Send + Sync {
    fn routed_item_of(&self, session_id: &str) -> Option<RoutedItemRef>;
}

/// What a daemon does with a batch another daemon sent for a queue it holds: apply it as `os_user`'s
/// queue, once, and answer the changes written. The daemon's RPC handler names this port; the
/// implementation behind it is the queue's door.
#[async_trait]
pub trait RemoteSignalsApplier: Send + Sync {
    async fn apply_remote(
        &self,
        os_user: &str,
        batch: &RemoteItemSignals,
    ) -> Result<Vec<QueueChange>, StateSyncError>;
}

/// The direct call to a queue's host, for one OS user's queues; `None` when this daemon cannot call
/// a peer yet.
pub trait QueueHostRoutes: Send + Sync {
    fn route_for(&self, os_user: &str) -> Option<std::sync::Arc<dyn QueueHostRoute>>;
}

// ── `#queue-truth` 5/12: item state from a Coder target, where no daemon runs ───────────────────

/// Short, independent reads of a target session's files, each bounded in time — never the hook-log
/// follower's long-lived stream. The daemon fills it from the session's remote shell.
#[async_trait]
pub trait TargetFiles: Send + Sync {
    /// The item-state file's text; `None` when the target has written none.
    async fn read_state_file(&self) -> Result<Option<String>, String>;
    /// The hook log's size in bytes.
    async fn hook_log_size(&self) -> Result<u64, String>;
}

/// How far the daemon's hook-log follower has read the target's hook log, in bytes.
pub trait FollowerProgress: Send + Sync {
    fn offset(&self) -> u64;
}

/// A target session's event feed stalled, or recovered — for the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedAnnouncement {
    Stalled {
        session_id: String,
        since_unix_ms: u64,
        reason: String,
    },
    Recovered {
        session_id: String,
    },
}

/// Where a stalled feed is announced; the daemon raises it as an operator notification.
#[async_trait]
pub trait FeedAnnouncer: Send + Sync {
    async fn announce(&self, announcement: FeedAnnouncement);
}

/// One pass over a target session's state: the daemon runs it every 15 s and on every line the
/// session's follower delivers.
#[async_trait]
pub trait TargetReconcile: Send + Sync {
    async fn reconcile(&self) -> Result<(), StateSyncError>;
}

// ── `#queue-truth` 6/12: what holds a ready item back ───────────────────────────────────────────

/// The facts outside the queue that holds are evaluated against — running checks from the GitHub
/// inbox, hosts from the host roster. The daemon fills it.
#[async_trait]
pub trait HoldFactsSource: Send + Sync {
    async fn facts(
        &self,
        queue_owner_session_id: &str,
    ) -> Result<tddy_work_queue_rules::readiness_holds::HoldFacts, String>;
}

pub use tddy_work_queue_rules::readiness_holds::{HoldFacts, HostFacts};

/// Re-evaluates a queue's readiness holds now — what an event that can change one (a session's
/// lifecycle, a roster update, an edit of the queue's limits) asks for. The daemon fills it; a queue
/// this daemon does not hold is not its to refresh. `os_user` owns the queue's sessions directory.
#[async_trait]
pub trait HoldsRefresh: Send + Sync {
    async fn refresh_holds(&self, os_user: &str, queue_owner_session_id: &str);
}

// ── `#queue-truth` 7/12: an item's pull request ──────────────────────────────────────────────────

/// A pull request's state, read from the daemon's GitHub inbox (cached, ETag-revalidated). The
/// daemon fills it; the queue keeps its own subscription per repository and calls
/// `QueuePrSync::on_pr_changed` on each event.
#[async_trait]
pub trait PrSnapshots: Send + Sync {
    async fn snapshot(
        &self,
        repo: &str,
        number: u64,
    ) -> Result<tddy_work_queue_rules::pr_changes::PrSnapshot, String>;
}

/// What an assignment edit tells the queue's PR sync: the queue as edited, whose items now carry
/// their pull requests. The sync starts the ones it did not have, re-points the ones that moved and stops the
/// rest, clearing their `pr.*` signals. Best effort — the queue is the source of truth, so a
/// failure here changes no answer.
#[async_trait]
pub trait QueuePrAssignments: Send + Sync {
    async fn reconcile(
        &self,
        queue_owner_session_id: &str,
        queue: &tddy_changeset_format::changeset::WorkQueue,
    );
}

/// The PR sync of each OS user's queues on this daemon; `None` for a user whose queues this daemon
/// cannot write.
pub trait QueuePrSyncs: Send + Sync {
    fn for_user(&self, os_user: &str) -> Option<std::sync::Arc<dyn QueuePrAssignments>>;
}

// ── `#queue-truth` 9/12: questions to the operator ───────────────────────────────────────────────

/// An item's PR body, read and rewritten — the daemon fills it from `GithubPrInsightApi`
/// (`get_pr`, `patch_pr_title_body`) for the item's repository.
#[async_trait]
pub trait PrBodies: Send + Sync {
    async fn body(&self, number: u64) -> Result<String, String>;
    async fn set_body(&self, number: u64, body: &str) -> Result<(), String>;
}

/// What the owner asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskOperator {
    pub question: String,
    pub options: Vec<tddy_changeset_format::changeset::QuestionOption>,
    pub recommendation: Option<String>,
    pub rationale: String,
    pub asked_by: String,
}

/// What an answer did: the decision recorded, and whether it reached the PR body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerOutcome {
    pub decision: tddy_changeset_format::changeset::ItemDecision,
    /// `Err` names why the PR body was not updated; the decision is kept for retry.
    pub mirrored: Result<(), String>,
}

/// Why asking or answering failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionError {
    UnknownItem,
    Refused(String),
    Store(String),
}

/// What asks, withdraws and answers a queue's questions to the operator on this daemon, for
/// `os_user`'s queues. The daemon's tool handler and RPC handler call it, each with the
/// [`PrBodies`] of the item's project (whose GitHub account only they can reach); the daemon fills
/// it, building the queue's door and `OperatorDecisions` behind it.
#[async_trait]
pub trait QueueOperatorDecisions: Send + Sync {
    async fn ask(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        ask: AskOperator,
        bodies: std::sync::Arc<dyn PrBodies>,
    ) -> Result<(), DecisionError>;

    async fn withdraw(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        bodies: std::sync::Arc<dyn PrBodies>,
    ) -> Result<(), DecisionError>;

    async fn answer(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        option_id: &str,
        decided_by: &str,
        bodies: std::sync::Arc<dyn PrBodies>,
    ) -> Result<AnswerOutcome, DecisionError>;
}

impl std::fmt::Display for DecisionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownItem => write!(f, "the queue holds no such item"),
            Self::Refused(reason) => write!(f, "refused: {reason}"),
            Self::Store(reason) => write!(f, "work queue store: {reason}"),
        }
    }
}

/// The queues `os_user` holds on this daemon, and the door that writes their items' signals here —
/// what a write that runs beside the queue's own edits is built over. The daemon fills it; `None`
/// for a user with no sessions base.
pub trait QueueDoors: Send + Sync {
    fn doors_for(
        &self,
        os_user: &str,
    ) -> Option<(
        tddy_changeset_format::session_work_queue::SessionWorkQueues,
        std::sync::Arc<dyn QueueStateSync>,
    )>;
}

// ── `#queue-truth` 10/12: an item's worktree ─────────────────────────────────────────────────────

/// A session's worktree as the worktree service sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeFacts {
    pub host: String,
    pub path: String,
    pub size_bytes: Option<u64>,
    pub seen: tddy_work_queue_rules::worktree_state::WorktreeObservation,
}

/// The worktree service, read for one session; the daemon fills it. `None`: the session has no
/// worktree on record.
#[async_trait]
pub trait WorktreeFactsSource: Send + Sync {
    async fn worktree_of(&self, session_id: &str) -> Result<Option<WorktreeFacts>, String>;
}

/// Asks for an item's worktree to be read again and recorded, in the background — the daemon's,
/// which measures the worktree off the session's notification path. Never blocks, never fails: a
/// read that failed is the daemon's to log.
pub trait WorktreeRefresh: Send + Sync {
    fn refresh_worktree_of(&self, session_id: &str);
}

/// What the worktree service saw of a worktree — the part of [`WorktreeFacts`] the daemon fills.
pub use tddy_work_queue_rules::worktree_state::WorktreeObservation;

/// What writes a session's report to its own item, for `os_user`'s queues (`#queue-truth` 11/12). The
/// daemon's tool handler calls it with the item as routed: a queue held here is written through the
/// door and answers at once; a queue held by another daemon is sent now, answering once that daemon
/// has the report, or failing naming the daemon and why — the report then waits in the outbox for
/// the next delivery pass. The daemon fills it.
#[async_trait]
pub trait QueueSessionReports: Send + Sync {
    async fn report(
        &self,
        os_user: &str,
        item: &RoutedItemRef,
        session_id: &str,
        report: &tddy_work_queue_rules::item_reports::ItemReport,
    ) -> Result<Vec<QueueChange>, StateSyncError>;
}

// ── `#queue-truth` 12/12: the queue's trunk ──────────────────────────────────────────────────────

/// What the daemon's GitHub inbox knows of a queue's trunk; the daemon fills it from
/// `branch_commits` and `checks_at(tip)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrunkReading {
    pub branch: String,
    pub tip_sha: String,
    pub checks: tddy_changeset_format::changeset::TrunkChecks,
    /// The items whose pull request is behind the trunk (GitHub's `mergeable_state` reads `behind`).
    /// No count: the inbox's rows hold none, and a field nothing fills is not kept.
    pub behind: std::collections::BTreeSet<String>,
}

#[async_trait]
pub trait TrunkReadings: Send + Sync {
    async fn read_trunk(&self, queue_owner_session_id: &str) -> Result<TrunkReading, String>;
}

/// Reads a queue's trunk again now — what an event that can change it (a commit on the trunk, its
/// checks at the tip settling) asks for. The daemon fills it; a queue this daemon does not hold is
/// not its to refresh. `os_user` owns the queue's sessions directory.
#[async_trait]
pub trait TrunkRefresh: Send + Sync {
    async fn refresh_trunk(&self, os_user: &str, queue_owner_session_id: &str);
}
