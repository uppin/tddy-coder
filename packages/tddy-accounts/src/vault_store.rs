//! The production [`AccountStore`]: the vaults a daemon holds, found by the session's subject.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tddy_accounts_api::api::SessionSubjectResolver;
use tddy_accounts_records::{
    defaults_of, open_vault_of, records_of, refusal_of, stamp_account_identity,
    unclaimed_account_id, AccountsError, LinkedIdentity, ProviderAccount, META_DEFAULT_FOR,
};
use tddy_credentials_api::api::{
    AccountId, CredentialRecord, CredentialVault, CredentialVaults, ProviderId,
};

use crate::provider_account::{ProviderAccountDefaults, ProviderAccountStore};
use crate::store::AccountStore;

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
        let subject = self.subject_of_token(session_token)?;
        stamp_account_identity(
            &*self.vaults,
            &subject,
            provider,
            account,
            identity,
            now_secs()?,
        )
    }

    /// The subject the token's session belongs to.
    fn subject_of_token(&self, session_token: &str) -> Result<String, AccountsError> {
        (self.subject_of)(session_token).ok_or(AccountsError::NoSuchSession)
    }

    /// The subject the token's session belongs to, and its vault, open on this daemon — see
    /// [`open_vault_of`].
    fn vault_for(
        &self,
        session_token: &str,
    ) -> Result<(String, Arc<dyn CredentialVault>), AccountsError> {
        let subject = self.subject_of_token(session_token)?;
        let vault = open_vault_of(&*self.vaults, &subject)?;
        Ok((subject, vault))
    }
}

impl AccountStore for SessionVaultAccountStore {
    fn list(&self, session_token: &str) -> Result<Vec<CredentialRecord>, AccountsError> {
        records_of(&*self.vaults, &self.subject_of_token(session_token)?)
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
