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
    next: Duration,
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
            next: initial,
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
        if let Some(budget) = self.budget {
            if self.attempts >= budget {
                return None;
            }
        }
        let delay = self.next;
        self.next = self.next.saturating_mul(self.factor).min(self.max);
        self.attempts += 1;
        Some(delay)
    }

    /// Start again from `initial` (call after a success).
    pub fn reset(&mut self) {
        self.attempts = 0;
        self.next = self.initial;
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
