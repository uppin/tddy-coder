//! What every [`CredentialVaults`] must do. The crates that implement it run these.

use tddy_credentials_contract::{
    AccountId, CredentialRecord, CredentialVault, CredentialVaults, ProviderId, SecretString,
    VaultError, VaultState, FIRST_VERSION,
};

/// Whose vault every check is made on.
pub const SUBJECT: &str = "ada";
/// The passphrase of that vault.
pub const PASSPHRASE: &str = "correct horse battery staple";
const A_WRONG_PASSPHRASE: &str = "incorrect horse battery staple";

/// A credential of `account` at `provider`.
#[must_use]
pub fn a_record(provider: &str, account: &str) -> CredentialRecord {
    CredentialRecord {
        provider: ProviderId::new(provider),
        account: AccountId::new(account),
        label: format!("{account} at {provider}"),
        secret: SecretString::new(format!("secret-of-{account}")),
        metadata: Default::default(),
        updated_at: 1,
        version: FIRST_VERSION,
    }
}

/// `vaults` holds no vault of [`SUBJECT`]'s: a login waits until a passphrase creates one.
pub fn a_first_login_waits_until_a_passphrase_creates_the_vault(vaults: &dyn CredentialVaults) {
    let before = vaults.state(SUBJECT);
    let retained = vaults
        .retain(SUBJECT, a_record("github", "ada"))
        .expect("a login is retained");
    let waiting = (
        vaults.holds_pending(SUBJECT),
        vaults.use_open(SUBJECT).is_some(),
    );

    vaults
        .create(SUBJECT, &SecretString::new(PASSPHRASE))
        .expect("a first passphrase creates the vault");

    assert_eq!(
        (before, retained.state, retained.unlock_key.is_none(), waiting),
        (
            VaultState::Uninitialized,
            VaultState::Uninitialized,
            true,
            (true, false)
        )
    );
    assert_eq!(
        (
            vaults.state(SUBJECT),
            vaults.holds_pending(SUBJECT),
            open_vault(vaults).list(None)
        ),
        (VaultState::Open, false, Ok(vec![a_record("github", "ada")]))
    );
}

/// `vaults` holds [`SUBJECT`]'s vault under [`PASSPHRASE`], locked, with one GitHub record of
/// `ada`'s: a wrong passphrase changes nothing, and the right one opens it.
pub fn a_locked_vault_opens_by_its_passphrase_alone(vaults: &dyn CredentialVaults) {
    let before = (
        vaults.state(SUBJECT),
        vaults.use_open(SUBJECT).is_some(),
    );
    let wrong = SecretString::new(A_WRONG_PASSPHRASE);

    let refused = (
        vaults.unlock(SUBJECT, &wrong).err(),
        vaults.open_from_prompt(SUBJECT, &wrong),
        vaults.state(SUBJECT),
    );
    let opened = vaults.open_from_prompt(SUBJECT, &SecretString::new(PASSPHRASE));

    assert_eq!(before, (VaultState::Locked, false));
    assert_eq!(
        refused,
        (
            Some(VaultError::Locked),
            Err(VaultError::Locked),
            VaultState::Locked
        )
    );
    assert_eq!(
        (opened, vaults.state(SUBJECT), open_vault(vaults).list(None)),
        (
            Ok(()),
            VaultState::Open,
            Ok(vec![a_record("github", "ada")])
        )
    );
}

/// `vaults` holds no vault of [`SUBJECT`]'s: what is put is listed by provider then account.
pub fn records_are_listed_by_provider_then_account(vaults: &dyn CredentialVaults) {
    let vault = a_new_vault(vaults);
    for (provider, account) in [("meta", "key"), ("github", "grace")] {
        vault.put(a_record(provider, account)).expect("stored");
    }

    assert_eq!(
        (
            vault.list(None),
            vault.list(Some(&ProviderId::new("meta")))
        ),
        (
            Ok(vec![
                a_record("github", "ada"),
                a_record("github", "grace"),
                a_record("meta", "key")
            ]),
            Ok(vec![a_record("meta", "key")])
        )
    );
}

/// `vaults` holds no vault of [`SUBJECT`]'s: a second put of one account replaces the record, and
/// removing an account that is not held changes nothing.
pub fn a_put_replaces_and_removing_what_is_not_held_is_ok(vaults: &dyn CredentialVaults) {
    let vault = a_new_vault(vaults);
    let mut renamed = a_record("github", "ada");
    renamed.label = "Work".to_string();

    vault.put(renamed.clone()).expect("stored");
    let absent = vault.remove(&ProviderId::new("github"), &AccountId::new("nobody"));

    assert_eq!(
        (absent, vault.list(None)),
        (Ok(()), Ok(vec![renamed]))
    );
}

/// A recorded GitHub refusal is answered until a new login is retained.
pub fn a_new_login_clears_a_recorded_rejection(vaults: &dyn CredentialVaults) {
    a_new_vault(vaults);
    vaults.record_github_rejection(SUBJECT, "Bad credentials");
    let recorded = vaults.github_rejection(SUBJECT);

    vaults
        .retain(SUBJECT, a_record("github", "ada"))
        .expect("a login is retained");

    assert_eq!(
        (recorded, vaults.github_rejection(SUBJECT)),
        (Some("Bad credentials".to_string()), None)
    );
}

/// [`SUBJECT`]'s vault, just created over one GitHub record of `ada`'s.
pub fn a_new_vault(vaults: &dyn CredentialVaults) -> std::sync::Arc<dyn CredentialVault> {
    vaults
        .retain(SUBJECT, a_record("github", "ada"))
        .expect("a login is retained");
    vaults
        .create(SUBJECT, &SecretString::new(PASSPHRASE))
        .expect("a first passphrase creates the vault");
    open_vault(vaults)
}

fn open_vault(vaults: &dyn CredentialVaults) -> std::sync::Arc<dyn CredentialVault> {
    vaults.use_open(SUBJECT).expect("the vault is open")
}
