//! The port this service reads the credential store through.
//!
//! Expressed over `tddy-credentials`' **data** types rather than over its `SessionVault`, for two
//! reasons. A `SessionVault` can only be obtained by sealing or opening a real file, so a test of
//! this crate's grouping would be a test of that crate's cryptography. And resolving a
//! `session_token` to the vault it unlocks is the daemon's job, not this crate's — the port is the
//! seam where that resolution happens.

use tddy_accounts_records::AccountsError;
use tddy_credentials_api::api::{AccountId, CredentialRecord, ProviderId};

/// Read and curate credential records on behalf of one session.
///
/// Every method takes the caller's `session_token` rather than a pre-opened handle: the token is what
/// names the subject whose vault is meant, so there is nothing to look up until it is resolved.
pub trait AccountStore: Send + Sync {
    /// Every record the session's vault holds, in the store's own `(provider, account)` order.
    fn list(&self, session_token: &str) -> Result<Vec<CredentialRecord>, AccountsError>;

    /// Rename one record. Returns the record as it now stands, with `account` unchanged — a rename
    /// that moved the identity would silently break `#keyring` 5/9's project assignments. A record
    /// that is not there is [`AccountsError::NotFound`].
    fn set_label(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
        label: &str,
    ) -> Result<CredentialRecord, AccountsError>;

    /// Forget one record. Removing one that is not there is not an error — the caller wanted it
    /// gone, and it is.
    fn remove(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<(), AccountsError>;
}
