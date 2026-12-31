//! The ports `accounts.AccountsService` reaches provider accounts through. What a provider account
//! is, and how a vault record spells one, is `tddy-accounts-records`'s.

use async_trait::async_trait;
use tddy_accounts_records::{ProviderAccount, ProviderEndpoints, WireProtocol};
use tddy_credentials_api::api::{AccountId, CredentialRecord, SecretString};

use crate::store::AccountsError;

/// Asks a provider endpoint which models it serves, with one account's key.
///
/// A port, because the HTTP client is the daemon's: this crate stays free of a network stack. The
/// same call is the connect-time check that a key works.
#[async_trait]
pub trait ProviderModelProbe: Send + Sync {
    /// The model ids the endpoint lists, or the provider's own reason it refused.
    async fn list_models(
        &self,
        endpoints: &ProviderEndpoints,
        api_key: &SecretString,
    ) -> Result<Vec<String>, String>;
}

/// Where provider accounts are written and read, per signed-in session.
pub trait ProviderAccountStore: Send + Sync {
    /// Store a newly connected account in the session owner's vault, never over a held record.
    ///
    /// The account is stored under `account.account`, or — when that id is already held — under
    /// `tddy_accounts_records::unclaimed_account_id` of it, decided atomically with the write: two
    /// connects asking for the same id at once get two ids, and neither replaces the other. The
    /// record as written, carrying the id it was given.
    fn put_provider_account(
        &self,
        session_token: &str,
        account: &ProviderAccount,
    ) -> Result<CredentialRecord, AccountsError>;

    /// The provider account `account` names in the session owner's vault.
    fn provider_account(
        &self,
        session_token: &str,
        account: &AccountId,
    ) -> Result<ProviderAccount, AccountsError>;
}

/// Which harness can run on which provider account — the daemon's route matrix, behind a port so
/// this crate does not depend on the harness crates.
pub trait RouteSupport: Send + Sync {
    /// `Err(reason)` when `harness` cannot run on any provider account (Cursor's agent).
    fn harness_routable(&self, harness: &str) -> Result<(), String>;
    /// `Err(reason)` when `harness` cannot run on an account of `preset` serving `protocols`.
    fn supports(&self, harness: &str, preset: &str, protocols: &[&str]) -> Result<(), String>;
}

/// `Err(reason)` for the first of `harnesses` that `account` cannot drive, per `matrix`.
pub(crate) fn refuse_undrivable(
    matrix: &dyn RouteSupport,
    account: &ProviderAccount,
    harnesses: &[String],
) -> Result<(), String> {
    let protocols: Vec<&str> = account
        .wire_protocols()
        .into_iter()
        .map(WireProtocol::as_str)
        .collect();
    harnesses.iter().try_for_each(|harness| {
        matrix
            .harness_routable(harness)
            .and_then(|()| matrix.supports(harness, account.preset.id, &protocols))
    })
}

/// Where a person's per-harness defaults are changed.
pub trait ProviderAccountDefaults: Send + Sync {
    /// Make `account` the default for each of `harnesses`, clearing those harnesses from any other
    /// account; returns every record that changed.
    fn set_provider_account_defaults(
        &self,
        session_token: &str,
        account: &AccountId,
        harnesses: &[String],
    ) -> Result<Vec<CredentialRecord>, AccountsError>;
}
