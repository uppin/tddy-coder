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
