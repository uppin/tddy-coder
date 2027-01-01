//! When a target session's event feed counts as stalled (`#queue-truth` 5/12): the hook-log follower
//! more than [`FOLLOWER_LAG_LIMIT`] behind the log, or the daemon's reads of the target failing for
//! more than [`READ_FAILURE_LIMIT`]. A stall is told once, and its end once.

use std::time::Duration;

/// How long the follower may stay behind the log it follows.
pub const FOLLOWER_LAG_LIMIT: Duration = Duration::from_secs(60);
/// How long reads of the target may fail.
pub const READ_FAILURE_LIMIT: Duration = Duration::from_secs(120);

/// The signal key a stall is shown under on the item.
pub const SESSION_EVENTS_KEY: &str = "session.events";

/// What one read of the target found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedObservation {
    /// The hook log holds `log_size` bytes; the follower has delivered `follower_offset` of them.
    Read { log_size: u64, follower_offset: u64 },
    /// The read failed.
    ReadFailed { reason: String },
}

/// A change in the feed's health, to show on the item and tell the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedChange {
    Stalled { since_unix_ms: u64, reason: String },
    Recovered,
}

/// A target session's feed over time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedWatch {
    pub behind_since_unix_ms: Option<u64>,
    pub failing_since_unix_ms: Option<u64>,
    pub stalled: bool,
}

impl FeedWatch {
    /// Take `observation` at `now_unix_ms`; answers a change only when the feed becomes stalled or
    /// recovers.
    pub fn observe(
        &mut self,
        now_unix_ms: u64,
        observation: &FeedObservation,
    ) -> Option<FeedChange> {
        // TODO(target-sync): implement
        let _ = (now_unix_ms, observation);
        None
    }
}
