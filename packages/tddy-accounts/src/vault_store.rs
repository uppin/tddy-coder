//! The production [`AccountStore`]: the vaults a daemon holds, found by the session's subject.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tddy_accounts_records::{
    defaults_of, unclaimed_account_id, LinkedIdentity, ProviderAccount, META_DEFAULT_FOR,
};
use tddy_credentials_api::api::{
    AccountId, CredentialRecord, CredentialVault, CredentialVaults, ProviderId, VaultError,
    VaultState,
};

use crate::provider_account::{ProviderAccountDefaults, ProviderAccountStore};
use crate::store::{AccountStore, AccountsError};

/// Resolve a `session_token` to the subject whose vault it may open, or `None` when the token names
/// no live session.
///
/// Injected rather than implemented here: verifying a session token is the daemon's job, and doing
/// it in this crate would pull in the auth stack this crate is kept free of. The shape matches the
/// daemon's own session-token resolver, so the daemon can hand that in unchanged.
pub type SessionSubjectResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// An [`AccountStore`] over the [`CredentialVaults`] a daemon keeps open, one per signed-in subject.
pub struct SessionVaultAccountStore {
    vaults: Arc<dyn CredentialVaults>,
    subject_of: SessionSubjectResolver,
    /// Held from choosing a new provider account's id to writing it, so two connects cannot pick
    /// the same free id and the second overwrite the first. The vault serialises each operation,
    /// not the read-then-write between them.
    new_provider_accounts: Mutex<()>,
}

impl SessionVaultAccountStore {
    #[must_use]
    pub fn new(vaults: Arc<dyn CredentialVaults>, subject_of: SessionSubjectResolver) -> Self {
        Self {
            vaults,
            subject_of,
            new_provider_accounts: Mutex::new(()),
        }
    }

    /// Stamp the identity derived from the record's own token onto it.
    ///
    /// The persist half of derivation: the commit path asked the provider who this token belongs
    /// to, and the answer is written back so the next resolution finds it. A record that is not
    /// there is [`AccountsError::NotFound`] — stamping mints no record.
    pub fn stamp_account_identity(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
        identity: &LinkedIdentity,
    ) -> Result<(), AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        // TODO(keyring): the read and the write are two separately serialised vault operations,
        // so a write to this record landing between them is overwritten with the record read
        // here. See docs/dev/todo/2026-10-04-keyring-accounts-rename-lost-update.md.
        let record = vault
            .get(provider, account)
            .map_err(|error| refusal_of(&subject, error))?
            .ok_or_else(|| AccountsError::NotFound {
                provider: provider.clone(),
                account: account.clone(),
            })?;
        vault
            .put(crate::stamped_record(&record, identity, now_secs()?))
            .map_err(|error| refusal_of(&subject, error))
    }

    /// The subject the token's session belongs to, and its vault, open on this daemon.
    ///
    /// A vault that is not open is never an empty listing: a [`VaultState::Locked`] one may hold
    /// accounts its passphrase would show, and an [`VaultState::Uninitialized`] one does not exist
    /// to be empty. Reading through [`CredentialVaults::use_open`] counts as a use, so a person
    /// looking at their accounts keeps the vault open for another idle lifetime.
    fn vault_for(
        &self,
        session_token: &str,
    ) -> Result<(String, Arc<dyn CredentialVault>), AccountsError> {
        let subject = (self.subject_of)(session_token).ok_or(AccountsError::NoSuchSession)?;
        if let Some(refusal) = refusal_for_closed(self.vaults.state(&subject)) {
            return Err(refusal);
        }
        match self.vaults.use_open(&subject) {
            Some(vault) => Ok((subject, vault)),
            // Closed between the two look-ups — idle eviction, the last sign-out, or its file
            // replaced. Whatever it is now is the answer; it was open a moment ago, and only a
            // reopen racing this read would make it read open again.
            None => Err(
                refusal_for_closed(self.vaults.state(&subject)).unwrap_or_else(|| {
                    AccountsError::Unavailable(
                        "the credential vault closed and reopened while it was being read; \
                         try again"
                            .to_string(),
                    )
                }),
            ),
        }
    }
}

/// What a vault in `state` refuses with — `None` when it is open and can be read.
pub(crate) fn refusal_for_closed(state: VaultState) -> Option<AccountsError> {
    match state {
        VaultState::Open => None,
        VaultState::Locked => Some(AccountsError::Locked),
        VaultState::Uninitialized => Some(AccountsError::Uninitialized),
    }
}

impl AccountStore for SessionVaultAccountStore {
    fn list(&self, session_token: &str) -> Result<Vec<CredentialRecord>, AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        vault
            .list(None)
            .map_err(|error| refusal_of(&subject, error))
    }

    fn set_label(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
        label: &str,
    ) -> Result<CredentialRecord, AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        // TODO(keyring): the read and the write are two separately serialised vault operations, so
        // a write to this record landing between them is overwritten with the secret read here.
        // See docs/dev/todo/2026-10-04-keyring-accounts-rename-lost-update.md.
        let mut record = vault
            .get(provider, account)
            .map_err(|error| refusal_of(&subject, error))?
            .ok_or_else(|| AccountsError::NotFound {
                provider: provider.clone(),
                account: account.clone(),
            })?;
        record.label = label.to_string();
        vault
            .put(record.clone())
            .map_err(|error| refusal_of(&subject, error))?;
        Ok(record)
    }

    fn remove(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<(), AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        vault
            .remove(provider, account)
            .map_err(|error| refusal_of(&subject, error))
    }
}

/// What a person is told when the vault could not be read or written. Deliberately path-free.
const STORE_UNREADABLE: &str = "the credential store could not be read or written on this daemon";

/// `Locked` keeps its meaning. `Io` names server-side detail (file paths, OS errors), so the client
/// gets [`STORE_UNREADABLE`] and the log gets the full error with the subject it belongs to. Every
/// other variant's text is a fixed sentence written for the person — none of them names a path —
/// so it is passed on verbatim: it tells them, or the operator, which remedy applies.
pub fn refusal_of(subject: &str, error: VaultError) -> AccountsError {
    match error {
        VaultError::Locked => AccountsError::Locked,
        VaultError::Io(_) => {
            log::error!(
                target: "tddy_accounts",
                "credential store for {subject} could not be read or written: {error}"
            );
            AccountsError::Unavailable(STORE_UNREADABLE.to_string())
        }
        told @ (VaultError::FormatMismatch { .. }
        | VaultError::Uninitialized
        | VaultError::AlreadyInitialized
        | VaultError::NoFreshLogin
        | VaultError::AlreadyOpen
        | VaultError::TooManySetAside { .. }
        | VaultError::Crypto) => AccountsError::Unavailable(told.to_string()),
    }
}

impl ProviderAccountStore for SessionVaultAccountStore {
    fn put_provider_account(
        &self,
        session_token: &str,
        account: &ProviderAccount,
    ) -> Result<CredentialRecord, AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        // The guard protects no data of its own, so a panic while it was held leaves nothing torn.
        let _choosing_an_id = self
            .new_provider_accounts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let held = vault
            .list(None)
            .map_err(|error| refusal_of(&subject, error))?;
        let account = ProviderAccount {
            account: unclaimed_account_id(&account.account, &held),
            ..account.clone()
        };
        let record = account.to_record(now_secs()?);
        vault
            .put(record.clone())
            .map_err(|error| refusal_of(&subject, error))?;
        Ok(record)
    }

    fn provider_account(
        &self,
        session_token: &str,
        account: &AccountId,
    ) -> Result<ProviderAccount, AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        vault
            .list(None)
            .map_err(|error| refusal_of(&subject, error))?
            .iter()
            .filter(|record| &record.account == account)
            .find_map(ProviderAccount::from_record)
            .ok_or_else(|| AccountsError::NotFound {
                provider: ProviderId::new("provider-account"),
                account: account.clone(),
            })
    }
}

fn dedup_in_order(harnesses: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for harness in harnesses {
        if !kept.contains(harness) {
            kept.push(harness.clone());
        }
    }
    kept
}

fn now_secs() -> Result<u64, AccountsError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .map_err(|error| AccountsError::Unavailable(error.to_string()))
}

impl ProviderAccountDefaults for SessionVaultAccountStore {
    fn set_provider_account_defaults(
        &self,
        session_token: &str,
        account: &AccountId,
        harnesses: &[String],
    ) -> Result<Vec<CredentialRecord>, AccountsError> {
        let (subject, vault) = self.vault_for(session_token)?;
        // Serialises this read-modify-write against a connect and against another default change.
        let _changing_defaults = self
            .new_provider_accounts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let held = vault
            .list(None)
            .map_err(|error| refusal_of(&subject, error))?;
        let mut changed = Vec::new();
        // Only a provider account can be a default; a GitHub record sharing the id is left alone.
        for mut record in held
            .into_iter()
            .filter(|record| ProviderAccount::from_record(record).is_some())
        {
            let before = defaults_of(&record);
            let after: Vec<String> = if &record.account == account {
                dedup_in_order(harnesses)
            } else {
                before
                    .iter()
                    .filter(|harness| !harnesses.contains(harness))
                    .cloned()
                    .collect()
            };
            if after == before {
                continue;
            }
            if after.is_empty() {
                record.metadata.remove(META_DEFAULT_FOR);
            } else {
                record
                    .metadata
                    .insert(META_DEFAULT_FOR.to_string(), after.join(","));
            }
            // TODO(keyring): one vault operation per record, so a write landing between the list
            // and this put is overwritten with the record read here. See
            // docs/dev/todo/2026-10-04-keyring-accounts-rename-lost-update.md.
            vault
                .put(record.clone())
                .map_err(|error| refusal_of(&subject, error))?;
            changed.push(record);
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    const ADA: &str = "ada";

    #[test]
    fn a_locked_vault_stays_locked() {
        // Given
        let failure = VaultError::Locked;

        // When
        let refusal = refusal_of(ADA, failure);

        // Then
        assert_eq!(refusal, AccountsError::Locked);
    }

    #[test]
    fn an_io_failure_reaches_the_client_without_the_path_it_names() {
        // Given
        let failure = VaultError::Io(
            "/var/lib/tddy/auth/credentials-ada.vault: permission denied".to_string(),
        );

        // When
        let refusal = refusal_of(ADA, failure);

        // Then
        assert_eq!(
            refusal,
            AccountsError::Unavailable(STORE_UNREADABLE.to_string())
        );
    }

    #[test]
    fn a_failure_meant_for_the_person_keeps_its_reason() {
        // Given
        let failure = VaultError::TooManySetAside { kept: 5 };
        let reason = failure.to_string();

        // When
        let refusal = refusal_of(ADA, failure);

        // Then
        assert_eq!(refusal, AccountsError::Unavailable(reason));
    }
}
