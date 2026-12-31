//! One opened vault, held in memory.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tddy_credentials_contract::{
    AccountId, CredentialRecord, CredentialVault, ProviderId, VaultError,
};

use crate::held;

/// The records of one vault, ordered by provider then account.
pub(crate) struct InMemoryVault {
    records: Mutex<BTreeMap<(ProviderId, AccountId), CredentialRecord>>,
}

impl InMemoryVault {
    pub(crate) fn holding(records: Vec<CredentialRecord>) -> Self {
        Self {
            records: Mutex::new(
                records
                    .into_iter()
                    .map(|record| ((record.provider.clone(), record.account.clone()), record))
                    .collect(),
            ),
        }
    }
}

impl CredentialVault for InMemoryVault {
    fn put(&self, record: CredentialRecord) -> Result<(), VaultError> {
        held(&self.records).insert((record.provider.clone(), record.account.clone()), record);
        Ok(())
    }

    fn get(
        &self,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<Option<CredentialRecord>, VaultError> {
        Ok(held(&self.records)
            .get(&(provider.clone(), account.clone()))
            .cloned())
    }

    fn list(&self, provider: Option<&ProviderId>) -> Result<Vec<CredentialRecord>, VaultError> {
        Ok(held(&self.records)
            .values()
            .filter(|record| provider.is_none_or(|wanted| &record.provider == wanted))
            .cloned()
            .collect())
    }

    fn remove(&self, provider: &ProviderId, account: &AccountId) -> Result<(), VaultError> {
        held(&self.records).remove(&(provider.clone(), account.clone()));
        Ok(())
    }
}
