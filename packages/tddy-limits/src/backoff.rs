//! The shared retry-delay policy: exponential, capped, optionally budgeted.

use std::time::Duration;

/// Delays for successive retries: `initial`, then ×`factor` each attempt, never above `max`. With a
/// budget, [`Backoff::next_delay`] returns `None` once that many delays have been handed out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backoff {
    initial: Duration,
    max: Duration,
    factor: u32,
    budget: Option<u32>,
    attempts: u32,
}

impl Backoff {
    /// Doubling from `initial` up to `max`, with no budget.
    #[must_use]
    pub fn new(initial: Duration, max: Duration) -> Self {
        Self {
            initial,
            max,
            factor: 2,
            budget: None,
            attempts: 0,
        }
    }

    #[must_use]
    pub fn with_factor(mut self, factor: u32) -> Self {
        self.factor = factor;
        self
    }

    /// Give up after `attempts` delays.
    #[must_use]
    pub fn with_budget(mut self, attempts: u32) -> Self {
        self.budget = Some(attempts);
        self
    }

    /// The delay before the next retry, or `None` when the budget is spent.
    pub fn next_delay(&mut self) -> Option<Duration> {
        // TODO(limits): implement
        Some(self.initial)
    }

    /// Start again from `initial` (call after a success).
    pub fn reset(&mut self) {
        // TODO(limits): implement
    }

    /// How many delays have been handed out since the last reset.
    #[must_use]
    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// The cap.
    #[must_use]
    pub fn max(&self) -> Duration {
        self.max
    }
}
