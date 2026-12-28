//! What vault passphrases may cost a caller: the answers a passphrase throttle gives, and the
//! wrong passphrases it forgives before the first wait. The throttle itself is the vault's.

use std::time::Duration;

/// How many wrong passphrases a user may type before the first wait is imposed.
pub const FREE_WRONG_PASSPHRASES: u32 = 3;

/// A user still owes a wait for wrong passphrases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throttled {
    /// How long until the next attempt is taken.
    pub retry_after: Duration,
}

impl Throttled {
    /// The wait rounded up to whole seconds, so a retry after the stated time is never refused.
    #[must_use]
    pub fn whole_seconds(&self) -> u64 {
        self.retry_after.as_secs() + u64::from(self.retry_after.subsec_nanos() > 0)
    }
}

/// The daemon's key derivations have stopped (it is shutting down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleStopped;
