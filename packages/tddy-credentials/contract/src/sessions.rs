//! The session-side values: where a user's vault stands on a daemon, what a login or a reset was
//! told, and the clock a registry of open vaults reads. No vault is opened here.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::vault::UnlockKey;

/// Where one user's vault stands on this daemon, as a login or a refresh reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultState {
    /// Open in memory: credentials are readable and a new lineage is handed an unlock slot.
    Open,
    /// A vault file exists and nothing has opened it since this daemon started. Its passphrase, or
    /// a refresh presenting an unlock key, opens it.
    Locked,
    /// No vault file exists. Choosing a passphrase creates one.
    Uninitialized,
}

/// What a login's credential met: the vault's state, and — when it was open — the unlock key
/// handed to the signing-in lineage.
#[derive(Debug)]
pub struct Retained {
    pub state: VaultState,
    pub unlock_key: Option<UnlockKey>,
}

/// What a reset did: where the old vault was set aside (`None` when there was none), and the
/// unlock key to the fresh one.
#[derive(Debug)]
pub struct Reset {
    pub set_aside: Option<PathBuf>,
    pub unlock_key: UnlockKey,
}

/// Where a registry of open vaults reads the time from when deciding a pending credential's age —
/// `Instant::now` in a daemon, a clock the test moves by hand in a test.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// How long a sign-in's credential waits in memory for its vault to open, unless the daemon
/// configures otherwise (`SessionVaults::with_pending_lifetime`).
///
/// The waiting credential is a live GitHub token, unsealed, and it is also what permits a first
/// passphrase or a reset (see `SessionVaults::create`); neither should outlive the moment the
/// operator could reasonably be choosing a passphrase.
pub const PENDING_LOGIN_LIFETIME: Duration = Duration::from_secs(600);
