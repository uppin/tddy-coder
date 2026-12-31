//! Reading an owner's records, and stamping an identity on one, over the [`CredentialVaults`] port.
//! Nothing is kept here: a vault is reached only through the port the caller hands in.

use std::sync::Arc;

use tddy_credentials_contract::{
    AccountId, CredentialRecord, CredentialVault, CredentialVaults, ProviderId, VaultError,
    VaultState,
};

use crate::linking::{stamped_record, LinkedIdentity};

/// Why the store could not answer.
///
/// The five outcomes a listing must be able to tell apart are an open-and-empty store
/// (`Ok(vec![])`) and the four refusals other than [`AccountsError::NotFound`], which only a rename
/// can meet. Collapsing any pair of them would present a recoverable, explainable state as a
/// normal one — see the `#keyring` 4/9 PRD on why `vault_locked` and `vault_uninitialized` are
/// fields and not errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountsError {
    /// The token names no live session, so there is no subject and no vault to open. A refusal,
    /// never an empty listing.
    NoSuchSession,
    /// A vault exists and is not unlocked on this daemon — it restarted, or nothing has opened the
    /// vault since. Nothing is lost: its passphrase opens it, and so does a session refresh that
    /// presents an unlock key.
    Locked,
    /// No vault exists for this subject yet. Choosing a passphrase creates one; until then there is
    /// nothing to list, and that is not the same as an empty vault.
    Uninitialized,
    /// The vault is open and holds no record for this provider and account, so there is nothing to
    /// rename. The caller's view is stale — the account was removed, or was never linked — and that
    /// is the caller's to hear, not a failure of the store.
    NotFound {
        provider: ProviderId,
        account: AccountId,
    },
    /// I/O, corruption, or anything else that is neither of the above. Carries the reason **meant
    /// for the person** — which is not always the underlying error's text: an I/O failure names
    /// server-side paths, so it arrives here as a fixed, path-free sentence and its full detail is
    /// logged on the daemon instead. Never empty; a swallowed reason is what turns a one-line fix
    /// into an afternoon.
    Unavailable(String),
}

/// `subject`'s vault, open on this daemon, or why it cannot be read.
///
/// A vault that is not open is never an empty listing: a [`VaultState::Locked`] one may hold
/// accounts its passphrase would show, and an [`VaultState::Uninitialized`] one does not exist
/// to be empty. Reading through [`CredentialVaults::use_open`] counts as a use, so a person
/// looking at their accounts keeps the vault open for another idle lifetime.
pub fn open_vault_of(
    vaults: &dyn CredentialVaults,
    subject: &str,
) -> Result<Arc<dyn CredentialVault>, AccountsError> {
    if let Some(refusal) = refusal_for_closed(vaults.state(subject)) {
        return Err(refusal);
    }
    match vaults.use_open(subject) {
        Some(vault) => Ok(vault),
        // Closed between the two look-ups — idle eviction, the last sign-out, or its file
        // replaced. Whatever it is now is the answer; it was open a moment ago, and only a
        // reopen racing this read would make it read open again.
        None => Err(
            refusal_for_closed(vaults.state(subject)).unwrap_or_else(|| {
                AccountsError::Unavailable(
                    "the credential vault closed and reopened while it was being read; \
                     try again"
                        .to_string(),
                )
            }),
        ),
    }
}

/// Every record `subject`'s vault holds, in the store's own order.
pub fn records_of(
    vaults: &dyn CredentialVaults,
    subject: &str,
) -> Result<Vec<CredentialRecord>, AccountsError> {
    open_vault_of(vaults, subject)?
        .list(None)
        .map_err(|error| refusal_of(subject, error))
}

/// Stamp the identity derived from the record's own token onto it.
///
/// The persist half of derivation: the commit path asked the provider who this token belongs
/// to, and the answer is written back so the next resolution finds it. A record that is not
/// there is [`AccountsError::NotFound`] — stamping mints no record.
pub fn stamp_account_identity(
    vaults: &dyn CredentialVaults,
    subject: &str,
    provider: &ProviderId,
    account: &AccountId,
    identity: &LinkedIdentity,
    stamped_at: u64,
) -> Result<(), AccountsError> {
    let vault = open_vault_of(vaults, subject)?;
    // TODO(keyring): the read and the write are two separately serialised vault operations,
    // so a write to this record landing between them is overwritten with the record read
    // here. See docs/dev/todo/2026-10-04-keyring-accounts-rename-lost-update.md.
    let record = vault
        .get(provider, account)
        .map_err(|error| refusal_of(subject, error))?
        .ok_or_else(|| AccountsError::NotFound {
            provider: provider.clone(),
            account: account.clone(),
        })?;
    vault
        .put(stamped_record(&record, identity, stamped_at))
        .map_err(|error| refusal_of(subject, error))
}

/// What a vault in `state` refuses with — `None` when it is open and can be read.
pub fn refusal_for_closed(state: VaultState) -> Option<AccountsError> {
    match state {
        VaultState::Open => None,
        VaultState::Locked => Some(AccountsError::Locked),
        VaultState::Uninitialized => Some(AccountsError::Uninitialized),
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
