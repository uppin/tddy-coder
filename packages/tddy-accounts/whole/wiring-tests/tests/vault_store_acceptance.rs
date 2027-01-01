//! What the vault-backed account store answers over a real, sealed vault: listing, renaming,
//! removing, connecting and defaulting, and what a closed vault refuses with.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_accounts::{
    AccountStore, ProviderAccountDefaults, ProviderAccountStore, SessionVaultAccountStore,
};
use tddy_accounts_api::api::SessionSubjectResolver;
use tddy_accounts_records::{
    default_account_for, endpoints_for, preset, refusal_of, AccountsError, LinkedIdentity,
    ProviderAccount, META_DEFAULT_FOR, META_SUBJECT, META_SUBJECT_ID,
};
use tddy_credentials::{
    AccountId, CredentialRecord, CredentialStore, CredentialVaults, ProviderId, SecretString,
    SessionVault, SessionVaults, FIRST_VERSION,
};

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
    let store =
        SessionVaultAccountStore::new(Arc::clone(&vaults) as Arc<dyn CredentialVaults>, subject_of);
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
    let preset = preset(preset_id).expect("a known preset");
    ProviderAccount {
        account: AccountId::new(account),
        preset,
        label: account.to_string(),
        endpoints: endpoints_for(preset, None, None).expect("the preset's endpoints"),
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
        default_account_for(&held, "claude-cli"),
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
    let (_dir, _vault, store) = ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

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
    let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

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
            .map(|record| record.map(|record| (record.label, record.secret.expose().to_string()))),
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

fn a_meta_account(account: &str) -> ProviderAccount {
    let meta = preset("meta").expect("the meta preset");
    ProviderAccount {
        account: AccountId::new(account),
        preset: meta,
        label: "Meta hackathon".to_string(),
        endpoints: endpoints_for(meta, None, None).expect("meta endpoints"),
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
    let (_dir, vault, store) = ada_unlocked_her_vault_holding(vec![a_credential("ada", "Work")]);

    // When the identity derived from its token is stamped onto it
    store
        .stamp_account_identity(
            ADAS_SESSION,
            &ProviderId::new("github"),
            &AccountId::new("ada"),
            &LinkedIdentity {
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
        stamped.metadata.get(META_SUBJECT_ID),
        Some(&"101".to_string())
    );
    assert_eq!(stamped.metadata.get(META_SUBJECT), Some(&"ada".to_string()));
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
        &LinkedIdentity {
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
