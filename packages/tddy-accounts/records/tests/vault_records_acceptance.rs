//! The reads and the stamp over the vault port: a vault that cannot be read is refused, never
//! listed as empty, and a stamp mints no record.

use pretty_assertions::assert_eq;
use tddy_accounts_records::{records_of, stamp_account_identity, AccountsError, LinkedIdentity};
use tddy_credentials_contract::{AccountId, ProviderId};
use tddy_credentials_testing::InMemoryVaults;

const ADA: &str = "ada";
const ADAS_PASSPHRASE: &str = "correct horse battery staple";
const WHEN: u64 = 1_700_000_000;

fn adas_identity() -> LinkedIdentity {
    LinkedIdentity {
        subject_id: "101".to_string(),
        login: "ada".to_string(),
    }
}

#[test]
fn a_locked_vault_is_refused_rather_than_listed_as_empty() {
    // Given
    let vaults = InMemoryVaults::locked_for(ADA, ADAS_PASSPHRASE, Vec::new());

    // When
    let listed = records_of(&*vaults, ADA);

    // Then
    assert_eq!(listed, Err(AccountsError::Locked));
}

#[test]
fn a_vault_never_created_is_refused_rather_than_listed_as_empty() {
    // Given
    let vaults = InMemoryVaults::empty();

    // When
    let listed = records_of(&*vaults, ADA);

    // Then
    assert_eq!(listed, Err(AccountsError::Uninitialized));
}

#[test]
fn a_stamp_on_a_record_that_is_not_there_is_not_found() {
    // Given
    let vaults = InMemoryVaults::open_for(ADA, Vec::new());
    let provider = ProviderId::new("github");
    let account = AccountId::new("acct-ada");

    // When
    let stamped =
        stamp_account_identity(&*vaults, ADA, &provider, &account, &adas_identity(), WHEN);

    // Then
    assert_eq!(stamped, Err(AccountsError::NotFound { provider, account }));
}
