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

/// The signal text for a feed stalled since `since_unix_ms`: `events stalled since HH:MM UTC`.
pub fn stalled_text(since_unix_ms: u64) -> String {
    let minutes = since_unix_ms / 60_000;
    format!(
        "events stalled since {:02}:{:02} UTC",
        (minutes / 60) % 24,
        minutes % 60
    )
}

/// A target session's feed over time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedWatch {
    /// When the follower was first seen behind the log, while it still is.
    pub behind_since_unix_ms: Option<u64>,
    /// When reads of the target first failed, while they still do.
    pub failing_since_unix_ms: Option<u64>,
    /// The stall that was told, until it recovers: since when, and why.
    pub stall: Option<(u64, String)>,
}

impl FeedWatch {
    /// Take `observation` at `now_unix_ms`; answers a change only when the feed becomes stalled or
    /// recovers. A stall from a lagging follower ends when a read finds no stall; a failed read
    /// never ends one.
    pub fn observe(
        &mut self,
        now_unix_ms: u64,
        observation: &FeedObservation,
    ) -> Option<FeedChange> {
        let verdict = match observation {
            FeedObservation::Read {
                log_size,
                follower_offset,
            } => {
                self.failing_since_unix_ms = None;
                self.lag_verdict(now_unix_ms, *log_size, *follower_offset)
            }
            FeedObservation::ReadFailed { reason } => {
                let since = *self.failing_since_unix_ms.get_or_insert(now_unix_ms);
                exceeds(now_unix_ms, since, READ_FAILURE_LIMIT).then(|| (since, reason.clone()))
            }
        };
        match (verdict, &self.stall) {
            (Some((since_unix_ms, reason)), None) => {
                self.stall = Some((since_unix_ms, reason.clone()));
                Some(FeedChange::Stalled {
                    since_unix_ms,
                    reason,
                })
            }
            (None, Some(_)) if matches!(observation, FeedObservation::Read { .. }) => {
                self.stall = None;
                Some(FeedChange::Recovered)
            }
            _ => None,
        }
    }

    fn lag_verdict(
        &mut self,
        now_unix_ms: u64,
        log_size: u64,
        follower_offset: u64,
    ) -> Option<(u64, String)> {
        if follower_offset >= log_size {
            self.behind_since_unix_ms = None;
            return None;
        }
        let since = *self.behind_since_unix_ms.get_or_insert(now_unix_ms);
        exceeds(now_unix_ms, since, FOLLOWER_LAG_LIMIT).then(|| {
            (
                since,
                format!(
                    "the follower has read {follower_offset} of the hook log's {log_size} bytes"
                ),
            )
        })
    }
}

fn exceeds(now_unix_ms: u64, since_unix_ms: u64, limit: Duration) -> bool {
    now_unix_ms.saturating_sub(since_unix_ms) > limit.as_millis() as u64
}
