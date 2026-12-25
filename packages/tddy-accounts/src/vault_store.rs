//! The production [`AccountStore`]: the vaults a daemon holds, found by the session's subject.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tddy_credentials::{
    AccountId, CredentialRecord, ProviderId, SessionVault, SessionVaults, VaultError, VaultState,
};

use crate::linking::LinkedIdentity;
use crate::provider_account::{
    defaults_of, unclaimed_account_id, ProviderAccount, ProviderAccountDefaults,
    ProviderAccountStore, META_DEFAULT_FOR,
};
use crate::store::{AccountStore, AccountsError};

/// Resolve a `session_token` to the subject whose vault it may open, or `None` when the token names
/// no live session.
///
/// Injected rather than implemented here: verifying a session token is the daemon's job, and doing
/// it in this crate would pull in the auth stack this crate is kept free of. The shape matches the
/// daemon's own session-token resolver, so the daemon can hand that in unchanged.
pub type SessionSubjectResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// An [`AccountStore`] over the [`SessionVaults`] a daemon keeps open, one per signed-in subject.
pub struct SessionVaultAccountStore {
    vaults: Arc<SessionVaults>,
    subject_of: SessionSubjectResolver,
    /// Held from choosing a new provider account's id to writing it, so two connects cannot pick
    /// the same free id and the second overwrite the first. The vault serialises each operation,
    /// not the read-then-write between them.
    new_provider_accounts: Mutex<()>,
}

impl SessionVaultAccountStore {
    #[must_use]
    pub fn new(vaults: Arc<SessionVaults>, subject_of: SessionSubjectResolver) -> Self {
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
    /// to be empty. Reading through [`SessionVaults::use_open`] counts as a use, so a person
    /// looking at their accounts keeps the vault open for another idle lifetime.
    fn vault_for(&self, session_token: &str) -> Result<(String, Arc<SessionVault>), AccountsError> {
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
pub(crate) fn refusal_of(subject: &str, error: VaultError) -> AccountsError {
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
    use std::collections::BTreeMap;
    use std::path::Path;

    use pretty_assertions::assert_eq;
    use tddy_credentials::{CredentialStore, SecretString, FIRST_VERSION};

    use super::*;

    const ADA: &str = "ada";
    const ADAS_SESSION: &str = "session-token-for-ada";
    const ADAS_PASSPHRASE: &str = "correct horse battery staple";

    fn a_credential(account: &str, label: &str) -> CredentialRecord {
        CredentialRecord {
            provider: ProviderId::new("github"),
            account: AccountId::new(account),
            label: label.to_string(),
            secret: SecretString::new(format!("shhh-{account}")),
            metadata: BTreeMap::new(),
            updated_at: 1_726_700_000,
            version: FIRST_VERSION,
        }
    }

    fn adas_passphrase() -> SecretString {
        SecretString::new(ADAS_PASSPHRASE)
    }

    /// Ada chose a passphrase on an earlier run of the daemon, and her vault holds `records`.
    fn ada_created_her_vault_holding(dir: &Path, records: Vec<CredentialRecord>) {
        let vault = CredentialStore::create_on(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            &CredentialStore::path_in(dir, ADA),
            &adas_passphrase(),
            ADA,
        )
        .expect("Ada's vault is created");
        for record in records {
            vault.put(record).expect("the record is retained");
        }
    }

    /// A daemon's vault registry over `dir`, and the store whose resolver knows Ada's token.
    fn a_daemon_over(dir: &Path) -> (Arc<SessionVaults>, SessionVaultAccountStore) {
        let vaults = Arc::new(SessionVaults::new(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            dir,
        ));
        let subject_of: SessionSubjectResolver =
            Arc::new(|token: &str| (token == ADAS_SESSION).then(|| ADA.to_string()));
        let store = SessionVaultAccountStore::new(Arc::clone(&vaults), subject_of);
        (vaults, store)
    }

    /// A daemon on which Ada has unlocked her vault, holding `records`, with its open handle.
    fn ada_unlocked_her_vault_holding(
        records: Vec<CredentialRecord>,
    ) -> (
        tempfile::TempDir,
        Arc<SessionVault>,
        SessionVaultAccountStore,
    ) {
        let dir = tempfile::tempdir().expect("a temporary directory");
        ada_created_her_vault_holding(dir.path(), records);
        let (vaults, store) = a_daemon_over(dir.path());
        vaults
            .unlock(ADA, &adas_passphrase())
            .expect("Ada's passphrase opens her vault");
        let vault = vaults.get(ADA).expect("Ada's vault is open");
        (dir, vault, store)
    }

    fn accounts_in(
        listing: Result<Vec<CredentialRecord>, AccountsError>,
    ) -> Result<Vec<String>, AccountsError> {
        listing.map(|records| {
            records
                .into_iter()
                .map(|record| record.account.as_str().to_string())
                .collect()
        })
    }

    fn a_provider_account(preset_id: &str, account: &str) -> CredentialRecord {
        let preset = crate::provider_account::preset(preset_id).expect("a known preset");
        ProviderAccount {
            account: AccountId::new(account),
            preset,
            label: account.to_string(),
            endpoints: crate::provider_account::endpoints_for(preset, None, None)
                .expect("the preset's endpoints"),
            api_key: SecretString::new(format!("key-{account}")),
        }
        .to_record(1_760_000_000)
    }

    #[test]
    fn a_default_moves_to_the_account_named_and_survives_in_the_vault() {
        // Given Meta holds the Claude CLI default
        let mut meta = a_provider_account("meta", "meta");
        meta.metadata
            .insert(META_DEFAULT_FOR.to_string(), "claude-cli".to_string());
        let (_dir, _vault, store) =
            ada_unlocked_her_vault_holding(vec![meta, a_provider_account("fireworks", "fw")]);

        // When Fireworks is made the default for it
        let changed = store
            .set_provider_account_defaults(
                ADAS_SESSION,
                &AccountId::new("fw"),
                &["claude-cli".to_string()],
            )
            .expect("applied");

        // Then both rows changed, and a later read finds one holder
        assert_eq!(changed.len(), 2);
        let held = store.list(ADAS_SESSION).expect("listed");
        assert_eq!(
            crate::provider_account::default_account_for(&held, "claude-cli"),
            Some(AccountId::new("fw"))
        );
        assert!(!held
            .iter()
            .find(|r| r.account.as_str() == "meta")
            .expect("meta")
            .metadata
            .contains_key(META_DEFAULT_FOR));
    }

    #[test]
    fn a_github_record_sharing_the_accounts_id_never_becomes_a_default() {
        // Given Ada's GitHub login and her Meta account are both called "ada"
        let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![
            a_credential(ADA, "Ada on GitHub"),
            a_provider_account("meta", ADA),
        ]);

        // When the Meta account is made the Claude CLI default
        let changed = store
            .set_provider_account_defaults(
                ADAS_SESSION,
                &AccountId::new(ADA),
                &["claude-cli".to_string()],
            )
            .expect("applied");

        // Then only the provider account changed
        assert_eq!(changed.len(), 1);
        let github = vault
            .get(&ProviderId::new("github"), &AccountId::new(ADA))
            .expect("readable")
            .expect("held");
        assert!(!github.metadata.contains_key(META_DEFAULT_FOR));
    }

    #[test]
    fn lists_what_the_signed_in_subjects_open_vault_holds() {
        // Given
        let (_dir, _vault, store) = ada_unlocked_her_vault_holding(vec![
            a_credential("bob", "Bot"),
            a_credential("ada", "Work"),
        ]);

        // When
        let listing = store.list(ADAS_SESSION);

        // Then
        assert_eq!(
            accounts_in(listing),
            Ok(vec!["ada".to_string(), "bob".to_string()])
        );
    }

    #[test]
    fn a_token_no_session_owns_is_refused() {
        // Given
        let (_dir, _vault, store) =
            ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

        // When
        let listing = store.list("a-token-nobody-minted");

        // Then
        assert_eq!(listing, Err(AccountsError::NoSuchSession));
    }

    #[test]
    fn a_subject_with_no_vault_file_is_uninitialized_rather_than_empty() {
        // Given a daemon on which Ada has never chosen a passphrase
        let dir = tempfile::tempdir().expect("a temporary directory");
        let (_vaults, store) = a_daemon_over(dir.path());

        // When
        let listing = store.list(ADAS_SESSION);

        // Then
        assert_eq!(listing, Err(AccountsError::Uninitialized));
    }

    #[test]
    fn a_vault_that_exists_but_is_not_open_on_this_daemon_is_locked_rather_than_empty() {
        // Given Ada's vault, created earlier, and a daemon that has not opened it since it started
        let dir = tempfile::tempdir().expect("a temporary directory");
        ada_created_her_vault_holding(dir.path(), vec![a_credential("ada", "Work")]);
        let (_vaults, store) = a_daemon_over(dir.path());

        // When
        let listing = store.list(ADAS_SESSION);

        // Then
        assert_eq!(listing, Err(AccountsError::Locked));
    }

    #[test]
    fn renaming_in_a_vault_that_is_not_open_is_refused_as_locked() {
        // Given
        let dir = tempfile::tempdir().expect("a temporary directory");
        ada_created_her_vault_holding(dir.path(), vec![a_credential("ada", "Work")]);
        let (_vaults, store) = a_daemon_over(dir.path());

        // When
        let renamed = store.set_label(
            ADAS_SESSION,
            &ProviderId::new("github"),
            &AccountId::new("ada"),
            "Personal",
        );

        // Then
        assert_eq!(renamed, Err(AccountsError::Locked));
    }

    #[test]
    fn removing_from_a_vault_that_does_not_exist_is_refused_as_uninitialized() {
        // Given
        let dir = tempfile::tempdir().expect("a temporary directory");
        let (_vaults, store) = a_daemon_over(dir.path());

        // When
        let removed = store.remove(
            ADAS_SESSION,
            &ProviderId::new("github"),
            &AccountId::new("ada"),
        );

        // Then
        assert_eq!(removed, Err(AccountsError::Uninitialized));
    }

    #[test]
    fn renaming_changes_the_label_and_keeps_the_secret() {
        // Given
        let (_dir, vault, store) =
            ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

        // When
        store
            .set_label(
                ADAS_SESSION,
                &ProviderId::new("github"),
                &AccountId::new("ada"),
                "Personal",
            )
            .expect("the rename is retained");

        // Then
        assert_eq!(
            vault
                .get(&ProviderId::new("github"), &AccountId::new("ada"))
                .map(|record| record
                    .map(|record| (record.label, record.secret.expose().to_string()))),
            Ok(Some(("Personal".to_string(), "shhh-ada".to_string())))
        );
    }

    #[test]
    fn renaming_an_account_that_is_not_linked_is_refused_as_not_found() {
        // Given
        let (_dir, _vault, store) = ada_unlocked_her_vault_holding(vec![]);

        // When
        let renamed = store.set_label(
            ADAS_SESSION,
            &ProviderId::new("github"),
            &AccountId::new("nobody"),
            "Ghost",
        );

        // Then
        assert_eq!(
            renamed,
            Err(AccountsError::NotFound {
                provider: ProviderId::new("github"),
                account: AccountId::new("nobody"),
            })
        );
    }

    #[test]
    fn removing_forgets_exactly_that_record() {
        // Given
        let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![
            a_credential("ada", "Work"),
            a_credential("bob", "Bot"),
        ]);

        // When
        store
            .remove(
                ADAS_SESSION,
                &ProviderId::new("github"),
                &AccountId::new("bob"),
            )
            .expect("the removal is retained");

        // Then
        assert_eq!(
            accounts_in(vault.list(None).map_err(|error| refusal_of(ADA, error))),
            Ok(vec!["ada".to_string()])
        );
    }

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

    fn a_meta_account(account: &str) -> ProviderAccount {
        let meta = crate::provider_account::preset("meta").expect("the meta preset");
        ProviderAccount {
            account: AccountId::new(account),
            preset: meta,
            label: "Meta hackathon".to_string(),
            endpoints: crate::provider_account::endpoints_for(meta, None, None)
                .expect("meta endpoints"),
            api_key: SecretString::new("a-meta-key"),
        }
    }

    #[test]
    fn simultaneous_connects_asking_for_one_id_are_each_stored_under_their_own() {
        // Given
        let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![]);
        let store = Arc::new(store);

        // When
        let written: Vec<String> = std::thread::scope(|scope| {
            let connects: Vec<_> = (0..8)
                .map(|_| {
                    let store = Arc::clone(&store);
                    scope.spawn(move || {
                        store
                            .put_provider_account(ADAS_SESSION, &a_meta_account("meta-hackathon"))
                            .expect("the account is stored")
                    })
                })
                .collect();
            connects
                .into_iter()
                .map(|connect| connect.join().expect("the connect finished"))
                .map(|record| record.account.as_str().to_string())
                .collect()
        });

        // Then
        let mut stored =
            accounts_in(vault.list(None).map_err(|e| refusal_of(ADA, e))).expect("the vault lists");
        stored.sort();
        let mut written = written;
        written.sort();
        assert_eq!(stored, written);
        assert_eq!(stored.len(), 8);
    }

    #[test]
    fn stamping_persists_the_derived_identifiers_onto_the_vault_record() {
        // Given Ada's vault holding a record linked before the provider identifiers existed
        let (_dir, vault, store) =
            ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

        // When the identity derived from its token is stamped onto it
        store
            .stamp_account_identity(
                ADAS_SESSION,
                &ProviderId::new("github"),
                &AccountId::new("ada"),
                &crate::LinkedIdentity {
                    subject_id: "101".to_string(),
                    login: "ada".to_string(),
                },
            )
            .expect("the stamp is retained");

        // Then the vault's record carries both identifiers, and its secret is untouched
        let stamped = vault
            .get(&ProviderId::new("github"), &AccountId::new("ada"))
            .expect("the vault reads")
            .expect("the record is still held");
        assert_eq!(
            stamped.metadata.get(crate::META_SUBJECT_ID),
            Some(&"101".to_string())
        );
        assert_eq!(
            stamped.metadata.get(crate::META_SUBJECT),
            Some(&"ada".to_string())
        );
        assert_eq!(stamped.secret.expose(), "shhh-ada");
        assert_eq!(stamped.label, "Work");
    }

    #[test]
    fn stamping_a_record_the_vault_does_not_hold_is_refused_as_not_found() {
        // Given Ada's vault holding nothing
        let (_dir, _vault, store) = ada_unlocked_her_vault_holding(vec![]);

        // When a derived identity is stamped onto an account it does not hold
        let stamped = store.stamp_account_identity(
            ADAS_SESSION,
            &ProviderId::new("github"),
            &AccountId::new("nobody"),
            &crate::LinkedIdentity {
                subject_id: "101".to_string(),
                login: "ada".to_string(),
            },
        );

        // Then the refusal is NotFound: stamping mints no record
        assert_eq!(
            stamped,
            Err(AccountsError::NotFound {
                provider: ProviderId::new("github"),
                account: AccountId::new("nobody"),
            })
        );
    }

    #[test]
    fn a_connect_asking_for_a_held_id_is_numbered_and_leaves_the_held_record_alone() {
        // Given
        let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![]);
        store
            .put_provider_account(ADAS_SESSION, &a_meta_account("meta-hackathon"))
            .expect("the first account is stored");

        // When
        let second = ProviderAccount {
            api_key: SecretString::new("a-second-key"),
            ..a_meta_account("meta-hackathon")
        };
        let record = store
            .put_provider_account(ADAS_SESSION, &second)
            .expect("the second account is stored");

        // Then
        assert_eq!(record.account, AccountId::new("meta-hackathon-2"));
        let first = vault
            .get(&ProviderId::new("meta"), &AccountId::new("meta-hackathon"))
            .expect("the vault reads")
            .expect("the first account is still held");
        assert_eq!(first.secret.expose(), "a-meta-key");
    }
}
