//! The contract of `tddy-credentials`: what identifies a credential, the values that hold one,
//! and the ports it takes to read them. No crypto, no storage, no I/O.
//!
//! A provider is data, and an account is an identifier at one — both travel in advertisements,
//! journal lines and RPC responses, so every crate that names a credential depends on this
//! contract, through `tddy_credentials_api::api` or, for a test double, directly, rather than on
//! the vault that seals it.

use serde::{Deserialize, Serialize};

mod hex;
mod ports;
mod record;
mod secret;
mod sessions;
mod throttle;
mod vault;

pub use hex::{from_hex, to_hex};
pub use ports::{CredentialVault, CredentialVaultPorts, CredentialVaults, UnlockGate, UnlockTurn};
pub use record::{CredentialRecord, Tombstone, VaultEntry, FIRST_VERSION};
pub use secret::{SecretBytes, SecretString};
pub use sessions::{Clock, Reset, Retained, VaultState, PENDING_LOGIN_LIFETIME};
pub use throttle::{ThrottleStopped, Throttled, FREE_WRONG_PASSPHRASES};
pub use vault::{UnlockKey, VaultError, MAX_PASSPHRASE_CHARS, MIN_PASSPHRASE_CHARS};

/// Which service a credential authenticates against — `github`, `cloudflare`, `screen-sharing`.
///
/// A newtype rather than an enum: a provider is data, and adding one must not be a breaking change
/// to every `match` in the tree. Values are lowercase kebab-case by convention.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProviderId(String);

impl ProviderId {
    /// Name a provider.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Which account *at* that provider — a GitHub login, a Cloudflare account id.
///
/// Distinct from the identity of the user who owns the vault: one operator holds several accounts,
/// which is the requirement this model exists to serve.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AccountId(String);

impl AccountId {
    /// Name an account at a provider.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for AccountId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
