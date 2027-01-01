//! What the queue decides about its items' daemon-set state (`#queue-truth` 1/12), without a store:
//! how a batch of signal writes changes an item, which [`QueueChange`]s that makes, how many changes
//! the queue keeps, and how a session's lifecycle reads as a signal.
//!
//! Signals are tddy's own state about an item — apart from the agent's and the user's badges, which
//! nothing here reads or writes.

use tddy_changeset_format::changeset::{BadgeTone, QueueChange, WorkQueue};

/// The key a session's lifecycle is recorded under.
pub const SESSION_LIFECYCLE_KEY: &str = "session.lifecycle";

/// The source name the lifecycle subscriber writes as.
pub const SESSION_LIFECYCLE_SOURCE: &str = "session-lifecycle";

/// The longest signal text; a longer one is refused, never truncated.
pub const MAX_SIGNAL_TEXT_CHARS: usize = 80;

/// What one signal becomes: set to a text in a tone, or cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalWrite {
    pub key: String,
    /// `None` clears the signal.
    pub value: Option<SignalValue>,
}

/// A signal's text and tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalValue {
    pub text: String,
    pub tone: BadgeTone,
}

/// Why a batch of signal writes was refused; a refused batch changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalRefusal {
    /// The queue holds no item of this id.
    UnknownItem { item_id: String },
    /// A text longer than [`MAX_SIGNAL_TEXT_CHARS`].
    TextTooLong { key: String, chars: usize },
    /// An empty key.
    EmptyKey,
}

impl std::fmt::Display for SignalRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownItem { item_id } => write!(f, "no work item {item_id} in this queue"),
            Self::TextTooLong { key, chars } => write!(
                f,
                "signal {key}: {chars} characters, at most {MAX_SIGNAL_TEXT_CHARS}"
            ),
            Self::EmptyKey => write!(f, "a signal needs a key"),
        }
    }
}

/// Apply `writes` to `item_id`'s signals in `queue`, as `source` at `now_unix_ms`, and answer the
/// changes they made — each also appended to `queue.changes`, which keeps the newest
/// [`MAX_RECENT_QUEUE_CHANGES`](tddy_changeset_format::changeset::MAX_RECENT_QUEUE_CHANGES).
///
/// A write that leaves a signal as it was (same text and tone) is no change. Each change names the
/// revision the queue will be written at: one past `queue.revision`. The item's badges are never
/// touched. A refusal changes nothing.
pub fn apply_signal_writes(
    queue: &mut WorkQueue,
    item_id: &str,
    writes: &[SignalWrite],
    source: &str,
    now_unix_ms: u64,
) -> Result<Vec<QueueChange>, SignalRefusal> {
    // TODO(state-sync): implement
    let _ = (queue, item_id, writes, source, now_unix_ms);
    Ok(Vec::new())
}

/// Whether a change to a signal of `tone` should wake the queue's owner (an attention-kind
/// activity) rather than only be recorded: `warning` and `danger` wake it.
pub fn wakes_the_owner(tone: Option<&BadgeTone>) -> bool {
    // TODO(state-sync): implement
    let _ = tone;
    false
}

/// A session's lifecycle, as the queue records it on the session's item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionLifecycle {
    /// Waiting on a permission prompt.
    WaitingOnPermission,
    /// Waiting on a question the agent asked.
    WaitingOnQuestion,
    /// Its turn finished; waiting for its next prompt.
    IdleAfterTurn,
    /// Working.
    Running,
    /// The agent ended, with its outcome and whether that outcome is a failure.
    Ended { outcome: String, failed: bool },
}

/// The signal write a session lifecycle makes on its item, under [`SESSION_LIFECYCLE_KEY`]:
/// permission / question → `warning`, idle → `info`, running → `info`, ended → `danger` when it
/// failed, else `info`.
pub fn lifecycle_signal(lifecycle: &SessionLifecycle) -> SignalWrite {
    // TODO(state-sync): implement
    let _ = lifecycle;
    SignalWrite {
        key: SESSION_LIFECYCLE_KEY.to_string(),
        value: None,
    }
}
