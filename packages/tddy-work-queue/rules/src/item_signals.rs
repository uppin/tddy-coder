//! What the queue decides about its items' daemon-set state (`#queue-truth` 1/12), without a store:
//! how a batch of signal writes changes an item, which [`QueueChange`]s that makes, how many changes
//! the queue keeps, and how a session's lifecycle reads as a signal.
//!
//! Signals are tddy's own state about an item — apart from the agent's and the user's badges, which
//! nothing here reads or writes.

use tddy_changeset_format::changeset::{
    BadgeTone, ItemSignal, QueueChange, WorkQueue, MAX_RECENT_QUEUE_CHANGES,
};

/// The key a session's lifecycle is recorded under.
pub const SESSION_LIFECYCLE_KEY: &str = "session.lifecycle";

/// The key a usage limit's reset instant is recorded under (`#queue-truth` 8/12): epoch milliseconds
/// as decimal text, set while the item's session is stopped by a usage limit that named a reset time,
/// and cleared by every other lifecycle. Absent when the agent gave no time — none is guessed.
pub const USAGE_LIMIT_RESETS_KEY: &str = "usage_limit.resets_at";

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
    let item_index = validate(queue, item_id, writes)?;
    let revision = queue.revision + 1;
    let mut changes = Vec::new();
    for write in writes {
        let moved = write_signal(
            &mut queue.nodes[item_index].signals,
            write,
            source,
            now_unix_ms,
        );
        if let Some((before, after)) = moved {
            changes.push(QueueChange {
                revision,
                at_unix_ms: now_unix_ms,
                item_id: item_id.to_string(),
                key: write.key.clone(),
                before,
                after,
                source: source.to_string(),
            });
        }
    }
    queue.changes.extend(changes.iter().cloned());
    let excess = queue.changes.len().saturating_sub(MAX_RECENT_QUEUE_CHANGES);
    queue.changes.drain(..excess);
    Ok(changes)
}

/// A signal's text before and after a write; `None` where it was not set, or is cleared.
type SignalMove = (Option<String>, Option<String>);

/// Check the whole batch, so a refusal leaves the queue as it was; answers the item's index.
fn validate(
    queue: &WorkQueue,
    item_id: &str,
    writes: &[SignalWrite],
) -> Result<usize, SignalRefusal> {
    let item_index = queue
        .nodes
        .iter()
        .position(|item| item.node_id == item_id)
        .ok_or_else(|| SignalRefusal::UnknownItem {
            item_id: item_id.to_string(),
        })?;
    for write in writes {
        if write.key.is_empty() {
            return Err(SignalRefusal::EmptyKey);
        }
        let chars = write.value.as_ref().map_or(0, |v| v.text.chars().count());
        if chars > MAX_SIGNAL_TEXT_CHARS {
            return Err(SignalRefusal::TextTooLong {
                key: write.key.clone(),
                chars,
            });
        }
    }
    Ok(item_index)
}

/// Apply one write to an item's signals, keeping them unique by key and in the order they were
/// first set; answers what moved, or `None` when the signal already stood so.
fn write_signal(
    signals: &mut Vec<ItemSignal>,
    write: &SignalWrite,
    source: &str,
    now_unix_ms: u64,
) -> Option<SignalMove> {
    let position = signals.iter().position(|signal| signal.key == write.key);
    let Some(value) = &write.value else {
        let cleared = signals.remove(position?);
        return Some((Some(cleared.text), None));
    };
    let set = ItemSignal {
        key: write.key.clone(),
        text: value.text.clone(),
        tone: value.tone,
        source: source.to_string(),
        since_unix_ms: now_unix_ms,
    };
    let Some(index) = position else {
        signals.push(set);
        return Some((None, Some(value.text.clone())));
    };
    if signals[index].text == value.text && signals[index].tone == value.tone {
        return None;
    }
    let replaced = std::mem::replace(&mut signals[index], set);
    Some((Some(replaced.text), Some(value.text.clone())))
}

/// Whether a change to a signal of `tone` should wake the queue's owner (an attention-kind
/// activity) rather than only be recorded: `warning` and `danger` wake it.
pub fn wakes_the_owner(tone: Option<&BadgeTone>) -> bool {
    matches!(tone, Some(BadgeTone::Warning | BadgeTone::Danger))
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
    /// `#queue-truth` 8/12: the agent's turn stopped on a usage limit; `resets_at` is the reset time
    /// as the agent gave it (e.g. `15:00`), when it gave one, and `resets_at_unix_ms` the instant it
    /// names, when that could be worked out.
    UsageLimited {
        resets_at: Option<String>,
        resets_at_unix_ms: Option<u64>,
    },
}

/// The signal write a session lifecycle makes on its item, under [`SESSION_LIFECYCLE_KEY`]:
/// permission / question → `warning`, idle → `info`, running → `info`, ended → `danger` when it
/// failed, else `info`; usage-limited → `danger`, *stopped by a usage limit — resets HH:MM*.
pub fn lifecycle_signal(lifecycle: &SessionLifecycle) -> SignalWrite {
    let (text, tone) = match lifecycle {
        SessionLifecycle::WaitingOnPermission => (
            "waiting on a permission prompt".to_string(),
            BadgeTone::Warning,
        ),
        SessionLifecycle::WaitingOnQuestion => {
            ("waiting on a question".to_string(), BadgeTone::Warning)
        }
        SessionLifecycle::IdleAfterTurn => ("idle after its turn".to_string(), BadgeTone::Info),
        SessionLifecycle::Running => ("running".to_string(), BadgeTone::Info),
        SessionLifecycle::Ended { outcome, failed } => (
            format!("ended ({outcome})"),
            if *failed {
                BadgeTone::Danger
            } else {
                BadgeTone::Info
            },
        ),
        SessionLifecycle::UsageLimited { resets_at, .. } => (
            match resets_at {
                Some(time) => format!("stopped by a usage limit — resets {time}"),
                None => "stopped by a usage limit".to_string(),
            },
            BadgeTone::Danger,
        ),
    };
    SignalWrite {
        key: SESSION_LIFECYCLE_KEY.to_string(),
        value: Some(SignalValue { text, tone }),
    }
}

/// Every signal write a session lifecycle makes on its item: [`lifecycle_signal`], and the
/// [`USAGE_LIMIT_RESETS_KEY`] signal — set to the reset instant while the lifecycle is a usage limit
/// that named one, cleared under any other lifecycle, so a new turn (or an end) removes it.
pub fn lifecycle_signals(lifecycle: &SessionLifecycle) -> Vec<SignalWrite> {
    let resets = match lifecycle {
        SessionLifecycle::UsageLimited {
            resets_at_unix_ms: Some(instant),
            ..
        } => Some(SignalValue {
            text: instant.to_string(),
            tone: BadgeTone::Info,
        }),
        _ => None,
    };
    vec![
        lifecycle_signal(lifecycle),
        SignalWrite {
            key: USAGE_LIMIT_RESETS_KEY.to_string(),
            value: resets,
        },
    ]
}
