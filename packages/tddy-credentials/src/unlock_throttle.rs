//! What vault passphrases may cost a daemon: a bound on concurrent Argon2 key derivations, and
//! each user's backoff after wrong passphrases.
//!
//! One per daemon, shared by every path that opens a vault from a passphrase — `UnlockVault` and
//! the vault passphrase prompt (`#vault-prompt` 3/5) — so a second path is never an unthrottled
//! way to guess.
//!
//! Moved here from `tddy-github/src/auth_service/vault{,/backoff}.rs` (hand-moved: the
//! restructure engine cannot land the contracted `::unlock_throttle` shape — see
//! `docs/dev/todo/2026-12-20-unlock-throttle-module-move-engine-gap.md`). `tddy-github` maps
//! [`Throttled`] / [`ThrottleStopped`] onto its RPC statuses at its call sites.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{Semaphore, SemaphorePermit};

use crate::vault::VaultError;

/// How many wrong passphrases a user may type before the first wait is imposed.
pub const FREE_WRONG_PASSPHRASES: u32 = 3;

/// How many passphrase key derivations run at once, whoever asked for them.
///
/// Each is Argon2id over 19 MiB, tens of milliseconds of one core. They run on tokio's blocking
/// pool rather than on an RPC worker, and no more than this many at a time, so a flood of unlock
/// attempts — from one user or many — queues behind them instead of starving every other RPC.
const CONCURRENT_KEY_DERIVATIONS: usize = 2;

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
pub struct UnlockThrottle {
    derivations: Semaphore,
    backoff: PassphraseBackoff,
}

impl Default for UnlockThrottle {
    fn default() -> Self {
        Self {
            derivations: Semaphore::new(CONCURRENT_KEY_DERIVATIONS),
            backoff: PassphraseBackoff::default(),
        }
    }
}

impl UnlockThrottle {
    /// A turn to derive a key; waits while the daemon's other derivations are running.
    pub async fn turn(&self) -> Result<SemaphorePermit<'_>, ThrottleStopped> {
        self.derivations
            .acquire()
            .await
            .map_err(|_| ThrottleStopped)
    }

    /// Refused, naming the wait, while `login` still owes one for wrong passphrases. Asked once a
    /// turn is held, so attempts that queued behind a derivation are judged by its outcome.
    pub fn allow(&self, login: &str) -> Result<(), Throttled> {
        match self.backoff.retry_after(login, Instant::now()) {
            None => Ok(()),
            Some(retry_after) => Err(Throttled { retry_after }),
        }
    }

    /// Count what an attempt by `login` came to: a wrong passphrase extends their wait, a right
    /// one ends it.
    pub fn record<T>(&self, login: &str, outcome: &Result<T, VaultError>) {
        match outcome {
            Ok(_) => self.backoff.right(login),
            Err(VaultError::Locked) => self.backoff.wrong(login, Instant::now()),
            Err(_) => {}
        }
    }
}

/// How long a user waits before their vault's passphrase is tried again, after wrong ones.
///
/// The passphrase is the one secret that opens a vault with no browser key, and Argon2id only makes
/// each guess cost something; it does not limit how many are made. So after a few wrong ones in a
/// row, each further attempt for that user waits twice as long as the last, up to a ceiling. The
/// count is kept **in memory only**, per user, and a right passphrase clears it. A daemon restart
/// clears it too — the restart itself costs an attacker more than the wait it forgives.
#[derive(Default)]
pub struct PassphraseBackoff {
    wrong: Mutex<HashMap<String, WrongRun>>,
}

/// How many wrong passphrases in a row, and when the last one was given.
struct WrongRun {
    count: u32,
    last: Instant,
}

/// The wait after the first wrong passphrase past the free ones; each one after doubles it.
const FIRST_WAIT: Duration = Duration::from_secs(2);

/// The longest a user is ever asked to wait: a mistyping operator is never locked out for good.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);

impl PassphraseBackoff {
    /// How much longer `login` must wait before a passphrase of theirs is tried, at `now` —
    /// `None` when it may be tried at once.
    pub fn retry_after(&self, login: &str, now: Instant) -> Option<Duration> {
        let wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
        let run = wrong.get(login)?;
        let elapsed = now.saturating_duration_since(run.last);
        wait_after(run.count)
            .checked_sub(elapsed)
            .filter(|left| !left.is_zero())
    }

    /// `login` gave a wrong passphrase at `now`.
    pub fn wrong(&self, login: &str, now: Instant) {
        let mut wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
        let run = wrong.entry(login.to_string()).or_insert(WrongRun {
            count: 0,
            last: now,
        });
        run.count = run.count.saturating_add(1);
        run.last = now;
    }

    /// `login` gave the right passphrase: their run of wrong ones is over.
    pub fn right(&self, login: &str) {
        self.wrong
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(login);
    }
}

/// The wait owed after `count` wrong passphrases in a row.
fn wait_after(count: u32) -> Duration {
    let Some(past_the_free) = count.checked_sub(FREE_WRONG_PASSPHRASES + 1) else {
        return Duration::ZERO;
    };
    FIRST_WAIT
        .checked_mul(2u32.saturating_pow(past_the_free))
        .map_or(LONGEST_WAIT, |wait| wait.min(LONGEST_WAIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    const THE_OPERATOR: &str = "operator";
    const SOMEBODY_ELSE: &str = "somebody-else";

    /// A backoff that has seen `count` wrong passphrases from the operator, the last at `at`.
    fn after_wrong_passphrases(count: u32, at: Instant) -> PassphraseBackoff {
        let backoff = PassphraseBackoff::default();
        for _ in 0..count {
            backoff.wrong(THE_OPERATOR, at);
        }
        backoff
    }

    #[test]
    fn the_free_wrong_passphrases_cost_no_wait() {
        // Given
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES, now);

        // When
        let wait = backoff.retry_after(THE_OPERATOR, now);

        // Then
        assert_eq!(wait, None);
    }

    #[test]
    fn the_first_wrong_passphrase_past_the_free_ones_costs_the_first_wait() {
        // Given
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 1, now);

        // When
        let wait = backoff.retry_after(THE_OPERATOR, now);

        // Then
        assert_eq!(wait, Some(FIRST_WAIT));
    }

    #[test]
    fn each_further_wrong_passphrase_doubles_the_wait() {
        // Given
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 3, now);

        // When
        let wait = backoff.retry_after(THE_OPERATOR, now);

        // Then
        assert_eq!(wait, Some(FIRST_WAIT * 4));
    }

    #[test]
    fn the_wait_never_exceeds_the_ceiling() {
        // Given
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 60, now);

        // When
        let wait = backoff.retry_after(THE_OPERATOR, now);

        // Then
        assert_eq!(wait, Some(LONGEST_WAIT));
    }

    #[test]
    fn the_wait_counts_down_from_the_last_wrong_passphrase() {
        // Given a first wait owed since a moment ago
        let then = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 1, then);

        // When half of it has passed, and then all of it
        let halfway = backoff.retry_after(THE_OPERATOR, then + FIRST_WAIT / 2);
        let over = backoff.retry_after(THE_OPERATOR, then + FIRST_WAIT);

        // Then
        assert_eq!((halfway, over), (Some(FIRST_WAIT / 2), None));
    }

    #[test]
    fn the_right_passphrase_ends_the_run() {
        // Given an operator who is owed a wait
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 2, now);

        // When they give the right passphrase
        backoff.right(THE_OPERATOR);

        // Then their next attempt waits for nothing
        assert_eq!(backoff.retry_after(THE_OPERATOR, now), None);
    }

    #[test]
    fn one_users_wrong_passphrases_cost_another_nothing() {
        // Given an operator who is owed a wait
        let now = Instant::now();
        let backoff = after_wrong_passphrases(FREE_WRONG_PASSPHRASES + 5, now);

        // When somebody else unlocks their own vault
        let wait = backoff.retry_after(SOMEBODY_ELSE, now);

        // Then
        assert_eq!(wait, None);
    }
}
