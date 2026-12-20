//! What vault passphrases may cost a daemon: a bound on concurrent Argon2 key derivations, and
//! each user's backoff after wrong passphrases.
//!
//! One per daemon, shared by every path that opens a vault from a passphrase — `UnlockVault` and
//! the vault passphrase prompt (`#vault-prompt` 3/5) — so a second path is never an unthrottled
//! way to guess.
//!
//! TODO(vault-unlock-gate): the restructure-prerequisite commit moves `UnlockThrottle` and
//! `PassphraseBackoff` here from `tddy-github/src/auth_service/vault{,/backoff}.rs`, replacing these
//! stubs, and `tddy-github` maps [`Throttled`] / [`ThrottleStopped`] onto its RPC statuses.

use std::time::Duration;

use tokio::sync::SemaphorePermit;

use crate::vault::VaultError;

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

/// The daemon's one throttle over vault passphrases.
#[derive(Default)]
pub struct UnlockThrottle {
    _todo: (),
}

impl UnlockThrottle {
    /// A turn to derive a key; waits while the daemon's other derivations are running.
    pub async fn turn(&self) -> Result<SemaphorePermit<'_>, ThrottleStopped> {
        todo!("TODO(vault-unlock-gate): moved from tddy-github's auth service")
    }

    /// Refused, naming the wait, while `login` still owes one for wrong passphrases. Asked once a
    /// turn is held, so attempts that queued behind a derivation are judged by its outcome.
    pub fn allow(&self, login: &str) -> Result<(), Throttled> {
        let _ = login;
        todo!("TODO(vault-unlock-gate): moved from tddy-github's auth service")
    }

    /// Count what an attempt by `login` came to: a wrong passphrase extends their wait, a right
    /// one ends it.
    pub fn record<T>(&self, login: &str, outcome: &Result<T, VaultError>) {
        let _ = (login, outcome);
        todo!("TODO(vault-unlock-gate): moved from tddy-github's auth service")
    }
}
