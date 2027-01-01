//! How often a batch waiting for a queue's host is retried, and when a failing route is told to the
//! operator (`#queue-truth` 4/12).

use std::time::Duration;

/// The first retry's delay.
pub const FIRST_RETRY: Duration = Duration::from_secs(1);
/// The longest delay between retries.
pub const MAX_RETRY: Duration = Duration::from_secs(60);
/// How long a route may fail before the operator is told.
pub const FAILURE_WINDOW: Duration = Duration::from_secs(120);

/// The delay before retry `attempt` (1 for the first): doubling from [`FIRST_RETRY`], at most
/// [`MAX_RETRY`].
pub fn retry_delay(attempt: u32) -> Duration {
    // 2^6 seconds already exceeds the ceiling, so the shift stops growing there.
    let doublings = attempt.saturating_sub(1).min(6);
    (FIRST_RETRY * (1 << doublings)).min(MAX_RETRY)
}

/// What a route's health says to announce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthChange {
    /// The route has failed for longer than [`FAILURE_WINDOW`], first time.
    NowFailing { since_unix_ms: u64 },
    /// A route that was announced failing delivered again.
    Recovered,
}

/// A route's failures over time: when it started failing, and whether that was announced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RouteHealth {
    pub failing_since_unix_ms: Option<u64>,
    pub announced: bool,
}

impl RouteHealth {
    /// A delivery failed at `now_unix_ms`: answers [`HealthChange::NowFailing`] once, when the
    /// failures have lasted past [`FAILURE_WINDOW`].
    pub fn failed(&mut self, now_unix_ms: u64) -> Option<HealthChange> {
        let since = *self.failing_since_unix_ms.get_or_insert(now_unix_ms);
        let lasted_ms = now_unix_ms.saturating_sub(since);
        if self.announced || lasted_ms <= FAILURE_WINDOW.as_millis() as u64 {
            return None;
        }
        self.announced = true;
        Some(HealthChange::NowFailing {
            since_unix_ms: since,
        })
    }

    /// A delivery went through: answers [`HealthChange::Recovered`] when the failure had been
    /// announced.
    pub fn delivered(&mut self) -> Option<HealthChange> {
        let was_announced = self.announced;
        *self = Self::default();
        was_announced.then_some(HealthChange::Recovered)
    }
}
