//! This crate's vaults and throttle behind the interface's ports.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use crate::api::{
    AccountId, CredentialRecord, CredentialVault, CredentialVaults, ProviderId, Reset, Retained,
    SecretString, ThrottleStopped, Throttled, UnlockGate, UnlockKey, UnlockTurn, VaultError,
    VaultState,
};
use crate::{SessionVault, SessionVaults, UnlockThrottle};

impl CredentialVault for SessionVault {
    fn put(&self, record: CredentialRecord) -> Result<(), VaultError> {
        SessionVault::put(self, record)
    }

    fn get(
        &self,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<Option<CredentialRecord>, VaultError> {
        SessionVault::get(self, provider, account)
    }

    fn list(&self, provider: Option<&ProviderId>) -> Result<Vec<CredentialRecord>, VaultError> {
        SessionVault::list(self, provider)
    }

    fn remove(&self, provider: &ProviderId, account: &AccountId) -> Result<(), VaultError> {
        SessionVault::remove(self, provider, account)
    }
}

impl CredentialVaults for SessionVaults {
    fn state(&self, subject: &str) -> VaultState {
        SessionVaults::state(self, subject)
    }

    fn use_open(&self, subject: &str) -> Option<Arc<dyn CredentialVault>> {
        SessionVaults::use_open(self, subject).map(|vault| vault as Arc<dyn CredentialVault>)
    }

    fn holds_pending(&self, subject: &str) -> bool {
        SessionVaults::holds_pending(self, subject)
    }

    fn discard_pending(&self, subject: &str) {
        SessionVaults::discard_pending(self, subject);
    }

    fn github_rejection(&self, subject: &str) -> Option<String> {
        SessionVaults::github_rejection(self, subject)
    }

    fn record_github_rejection(&self, subject: &str, problem: &str) {
        SessionVaults::record_github_rejection(self, subject, problem);
    }

    fn retain(&self, subject: &str, record: CredentialRecord) -> Result<Retained, VaultError> {
        SessionVaults::retain(self, subject, record)
    }

    fn sign_in_without_credential(&self, subject: &str) -> Result<Retained, VaultError> {
        SessionVaults::sign_in_without_credential(self, subject)
    }

    fn unlock(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError> {
        SessionVaults::unlock(self, subject, passphrase)
    }

    fn create(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError> {
        SessionVaults::create(self, subject, passphrase)
    }

    fn reset(&self, subject: &str, new_passphrase: &SecretString) -> Result<Reset, VaultError> {
        SessionVaults::reset(self, subject, new_passphrase)
    }

    fn reopen(&self, unlock: &UnlockKey) -> Result<UnlockKey, VaultError> {
        SessionVaults::reopen(self, unlock)
    }

    fn forget(&self, unlock: &UnlockKey) -> Result<(), VaultError> {
        SessionVaults::forget(self, unlock)
    }

    fn open_from_prompt(&self, subject: &str, passphrase: &SecretString) -> Result<(), VaultError> {
        SessionVaults::open_from_prompt(self, subject, passphrase)
    }

    fn pending_lifetime(&self) -> Option<Duration> {
        SessionVaults::pending_lifetime(self)
    }

    fn idle_lifetime(&self) -> Option<Duration> {
        SessionVaults::idle_lifetime(self)
    }

    fn expire_pending(&self) -> usize {
        SessionVaults::expire_pending(self)
    }

    fn evict_idle(&self) -> usize {
        SessionVaults::evict_idle(self)
    }
}

impl UnlockGate for UnlockThrottle {
    fn turn(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<UnlockTurn<'_>, ThrottleStopped>> + Send + '_>> {
        Box::pin(async move {
            UnlockThrottle::turn(self)
                .await
                .map(|permit| Box::new(permit) as UnlockTurn<'_>)
        })
    }

    fn allow(&self, login: &str) -> Result<(), Throttled> {
        UnlockThrottle::allow(self, login)
    }

    fn record_outcome(&self, login: &str, outcome: Result<(), &VaultError>) {
        match outcome {
            Ok(()) => self.record(login, &Ok::<(), VaultError>(())),
            Err(error) => self.record(login, &Err::<(), _>(error.clone())),
        }
    }
}
