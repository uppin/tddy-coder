//! The credential vaults for tests: [`InMemoryVaults`], and [`contract_suite`], which every
//! [`CredentialVaults`] passes.
//!
//! A test whose subject is what a daemon does with an account takes the double. A test whose
//! subject is unlocking a vault (its passphrase, key derivation and throttle) takes the real one.

pub mod contract_suite;
mod vault;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tddy_credentials_contract::{
    CredentialRecord, CredentialVault, CredentialVaults, Reset, Retained, SecretBytes,
    SecretString, UnlockKey, VaultError, VaultState,
};

use vault::InMemoryVault;

/// The vaults of a daemon, held in memory: no file, no key derivation.
///
/// It answers what a session reads an account through. The methods no suite calls panic with
/// their name, so that a suite that needs one is told which.
#[derive(Default)]
pub struct InMemoryVaults {
    subjects: Mutex<HashMap<String, Subject>>,
    rejections: Mutex<HashMap<String, String>>,
}

/// What one subject has: a vault, and the credentials waiting for it to open.
#[derive(Default)]
struct Subject {
    vault: Option<Held>,
    pending: Vec<CredentialRecord>,
}

/// A vault that exists, open or locked.
struct Held {
    /// `None` for a vault that was built open, which no passphrase reopens.
    passphrase: Option<SecretString>,
    open: bool,
    records: Arc<InMemoryVault>,
}

impl InMemoryVaults {
    /// No subject has a vault yet.
    #[must_use]
    pub fn empty() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// `subject`'s vault is open and holds `records`.
    #[must_use]
    pub fn open_for(subject: &str, records: Vec<CredentialRecord>) -> Arc<Self> {
        Self::holding(subject, None, true, records)
    }

    /// `subject`'s vault exists under `passphrase`, holds `records`, and is locked.
    #[must_use]
    pub fn locked_for(
        subject: &str,
        passphrase: &str,
        records: Vec<CredentialRecord>,
    ) -> Arc<Self> {
        Self::holding(subject, Some(SecretString::new(passphrase)), false, records)
    }

    fn holding(
        subject: &str,
        passphrase: Option<SecretString>,
        open: bool,
        records: Vec<CredentialRecord>,
    ) -> Arc<Self> {
        let vaults = Self::default();
        held(&vaults.subjects).insert(
            subject.to_string(),
            Subject {
                vault: Some(Held {
                    passphrase,
                    open,
                    records: Arc::new(InMemoryVault::holding(records)),
                }),
                pending: Vec::new(),
            },
        );
        Arc::new(vaults)
    }

    /// Open `subject`'s vault with `passphrase` and seal what was waiting.
    fn open_with(&self, subject: &str, passphrase: &SecretString) -> Result<(), VaultError> {
        let mut subjects = held(&self.subjects);
        let entry = subjects
            .get_mut(subject)
            .ok_or(VaultError::Uninitialized)?;
        let vault = entry.vault.as_mut().ok_or(VaultError::Uninitialized)?;
        if vault.passphrase.as_ref() != Some(passphrase) {
            return Err(VaultError::Locked);
        }
        vault.open = true;
        for record in entry.pending.drain(..) {
            vault.records.put(record)?;
        }
        Ok(())
    }
}

/// A poisoned lock means another assertion already failed; what the map holds is still whole.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An unlock key to `subject`'s vault. Nothing is derived from it: `reopen` is not answered.
fn a_key_of(subject: &str) -> UnlockKey {
    UnlockKey::new(subject, "00", SecretBytes::new([0; 32]))
}

impl CredentialVaults for InMemoryVaults {
    fn state(&self, subject: &str) -> VaultState {
        match held(&self.subjects)
            .get(subject)
            .and_then(|entry| entry.vault.as_ref())
        {
            Some(vault) if vault.open => VaultState::Open,
            Some(_) => VaultState::Locked,
            None => VaultState::Uninitialized,
        }
    }

    fn use_open(&self, subject: &str) -> Option<Arc<dyn CredentialVault>> {
        held(&self.subjects)
            .get(subject)
            .and_then(|entry| entry.vault.as_ref())
            .filter(|vault| vault.open)
            .map(|vault| Arc::clone(&vault.records) as Arc<dyn CredentialVault>)
    }

    fn holds_pending(&self, subject: &str) -> bool {
        held(&self.subjects)
            .get(subject)
            .is_some_and(|entry| !entry.pending.is_empty())
    }

    fn discard_pending(&self, _subject: &str) {
        unimplemented!("InMemoryVaults::discard_pending")
    }

    fn github_rejection(&self, subject: &str) -> Option<String> {
        held(&self.rejections).get(subject).cloned()
    }

    fn record_github_rejection(&self, subject: &str, problem: &str) {
        held(&self.rejections).insert(subject.to_string(), problem.to_string());
    }

    fn retain(&self, subject: &str, record: CredentialRecord) -> Result<Retained, VaultError> {
        held(&self.rejections).remove(subject);
        if let Some(vault) = self.use_open(subject) {
            vault.put(record)?;
            return Ok(Retained {
                state: VaultState::Open,
                unlock_key: Some(a_key_of(subject)),
            });
        }
        let mut subjects = held(&self.subjects);
        let entry = subjects.entry(subject.to_string()).or_default();
        entry.pending.retain(|waiting| {
            (&waiting.provider, &waiting.account) != (&record.provider, &record.account)
        });
        entry.pending.push(record);
        let state = match entry.vault {
            Some(_) => VaultState::Locked,
            None => VaultState::Uninitialized,
        };
        Ok(Retained {
            state,
            unlock_key: None,
        })
    }

    fn sign_in_without_credential(&self, _subject: &str) -> Result<Retained, VaultError> {
        unimplemented!("InMemoryVaults::sign_in_without_credential")
    }

    fn unlock(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError> {
        self.open_with(subject, passphrase)?;
        Ok(a_key_of(subject))
    }

    fn create(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError> {
        {
            let mut subjects = held(&self.subjects);
            let entry = subjects.entry(subject.to_string()).or_default();
            if entry.pending.is_empty() {
                return Err(VaultError::NoFreshLogin);
            }
            if entry.vault.is_some() {
                return Err(VaultError::AlreadyInitialized);
            }
            entry.vault = Some(Held {
                passphrase: Some(passphrase.clone()),
                open: false,
                records: Arc::new(InMemoryVault::holding(Vec::new())),
            });
        }
        self.unlock(subject, passphrase)
    }

    fn reset(&self, _subject: &str, _new_passphrase: &SecretString) -> Result<Reset, VaultError> {
        unimplemented!("InMemoryVaults::reset")
    }

    fn reopen(&self, _unlock: &UnlockKey) -> Result<UnlockKey, VaultError> {
        unimplemented!("InMemoryVaults::reopen")
    }

    fn forget(&self, _unlock: &UnlockKey) -> Result<(), VaultError> {
        unimplemented!("InMemoryVaults::forget")
    }

    fn open_from_prompt(&self, subject: &str, passphrase: &SecretString) -> Result<(), VaultError> {
        self.open_with(subject, passphrase)
    }

    fn pending_lifetime(&self) -> Option<Duration> {
        unimplemented!("InMemoryVaults::pending_lifetime")
    }

    fn idle_lifetime(&self) -> Option<Duration> {
        unimplemented!("InMemoryVaults::idle_lifetime")
    }

    fn expire_pending(&self) -> usize {
        unimplemented!("InMemoryVaults::expire_pending")
    }

    fn evict_idle(&self) -> usize {
        unimplemented!("InMemoryVaults::evict_idle")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_login_waits_until_a_passphrase_creates_the_vault() {
        contract_suite::a_first_login_waits_until_a_passphrase_creates_the_vault(
            InMemoryVaults::empty().as_ref(),
        );
    }

    #[test]
    fn a_locked_vault_opens_by_its_passphrase_alone() {
        let vaults = InMemoryVaults::locked_for(
            contract_suite::SUBJECT,
            contract_suite::PASSPHRASE,
            vec![contract_suite::a_record("github", "ada")],
        );

        contract_suite::a_locked_vault_opens_by_its_passphrase_alone(vaults.as_ref());
    }

    #[test]
    fn records_are_listed_by_provider_then_account() {
        contract_suite::records_are_listed_by_provider_then_account(
            InMemoryVaults::empty().as_ref(),
        );
    }

    #[test]
    fn a_put_replaces_and_removing_what_is_not_held_is_ok() {
        contract_suite::a_put_replaces_and_removing_what_is_not_held_is_ok(
            InMemoryVaults::empty().as_ref(),
        );
    }

    #[test]
    fn a_new_login_clears_a_recorded_rejection() {
        contract_suite::a_new_login_clears_a_recorded_rejection(InMemoryVaults::empty().as_ref());
    }
}
