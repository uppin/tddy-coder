//! The ports a caller holds the vaults through: the registry of open vaults, one opened vault, and
//! the throttle over passphrase attempts. The vault crate implements them; the program's wiring
//! builds the implementations and hands them out.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use super::{
    AccountId, CredentialRecord, ProviderId, Reset, Retained, SecretString, ThrottleStopped,
    Throttled, UnlockKey, VaultError, VaultState,
};

/// An opened vault, scoped to one user.
pub trait CredentialVault: Send + Sync {
    /// Retain `record`, replacing any previous record for the same provider and account. `Ok` only
    /// once the record is durably stored.
    fn put(&self, record: CredentialRecord) -> Result<(), VaultError>;

    /// The record held for this provider and account, or `None` when none is.
    fn get(
        &self,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<Option<CredentialRecord>, VaultError>;

    /// Every record, or every record of one provider, ordered by provider then account.
    fn list(&self, provider: Option<&ProviderId>) -> Result<Vec<CredentialRecord>, VaultError>;

    /// Forget the record for this provider and account. Removing one that is not held is `Ok`.
    fn remove(&self, provider: &ProviderId, account: &AccountId) -> Result<(), VaultError>;
}

/// The vaults open right now, one per signed-in user, and the credentials waiting for one to open.
pub trait CredentialVaults: Send + Sync {
    /// Where `subject`'s vault stands on this daemon.
    fn state(&self, subject: &str) -> VaultState;

    /// `subject`'s vault if it is open, counting this as a use of it.
    fn use_open(&self, subject: &str) -> Option<Arc<dyn CredentialVault>>;

    /// Whether a credential of `subject`'s waits for the vault to open.
    fn holds_pending(&self, subject: &str) -> bool;

    /// Drop the credentials waiting for `subject`'s vault.
    fn discard_pending(&self, subject: &str);

    /// What GitHub last said when it refused `subject`'s stored credential.
    fn github_rejection(&self, subject: &str) -> Option<String>;

    /// Note that GitHub refused `subject`'s stored credential, and what it said.
    fn record_github_rejection(&self, subject: &str, problem: &str);

    /// Keep a login's credential: seal it when the vault is open, hold it pending otherwise.
    fn retain(&self, subject: &str, record: CredentialRecord) -> Result<Retained, VaultError>;

    /// A sign-in that brought no credential.
    fn sign_in_without_credential(&self, subject: &str) -> Result<Retained, VaultError>;

    /// Open the vault with its passphrase, minting an unlock key.
    fn unlock(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError>;

    /// Create the vault under `passphrase`.
    fn create(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError>;

    /// Set the old vault aside and start an empty one.
    fn reset(&self, subject: &str, new_passphrase: &SecretString) -> Result<Reset, VaultError>;

    /// Open the vault with a browser lineage's unlock key, rotating it.
    fn reopen(&self, unlock: &UnlockKey) -> Result<UnlockKey, VaultError>;

    /// Remove a lineage's unlock slot.
    fn forget(&self, unlock: &UnlockKey) -> Result<(), VaultError>;

    /// Open the vault from a prompt's answer, minting no unlock slot.
    fn open_from_prompt(&self, subject: &str, passphrase: &SecretString) -> Result<(), VaultError>;

    /// How long a pending credential is held, or `None` when it is never dropped.
    fn pending_lifetime(&self) -> Option<Duration>;

    /// How long an unused vault stays open, or `None` when it stays open.
    fn idle_lifetime(&self) -> Option<Duration>;

    /// Drop every pending credential that is past its lifetime, and say how many.
    fn expire_pending(&self) -> usize;

    /// Close every vault that is past its idle lifetime, and say how many.
    fn evict_idle(&self) -> usize;
}

/// A turn to derive a key, released when dropped.
pub type UnlockTurn<'a> = Box<dyn Send + 'a>;

/// The throttle over vault passphrases.
pub trait UnlockGate: Send + Sync {
    /// A turn to derive a key; waits while other derivations are running.
    fn turn(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<UnlockTurn<'_>, ThrottleStopped>> + Send + '_>>;

    /// Whether `login` may try a passphrase now.
    fn allow(&self, login: &str) -> Result<(), Throttled>;

    /// Note how `login`'s attempt ended.
    fn record_outcome(&self, login: &str, outcome: Result<(), &VaultError>);
}

/// The vaults and the throttle over them: what an `auth.AuthService` needs, so that neither is
/// wired without the other.
#[derive(Clone)]
pub struct CredentialVaultPorts {
    pub vaults: Arc<dyn CredentialVaults>,
    pub unlock_throttle: Arc<dyn UnlockGate>,
}
