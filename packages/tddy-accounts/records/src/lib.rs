//! The rules that turn vault records into an identity or a provider account, and the reads of an
//! owner's records over the vault port.
//!
//! Everything here answers from its arguments: no store of its own, no clock. A vault is reached
//! only through the [`CredentialVaults`](tddy_credentials_contract::CredentialVaults) port the
//! caller hands in. The linking flow and `accounts.AccountsService` are `tddy-accounts`'s.

mod identity;
mod linking;
pub mod local_gh;
mod provider_account;
mod resolver;
mod vault_records;

pub use identity::{
    acting_identity, acting_token, git_identity_of, ActingIdentity, ActingToken, GitIdentity,
    IdentityError, PROVIDER_GITHUB,
};
pub use linking::{stamped_record, LinkedIdentity, META_SUBJECT, META_SUBJECT_ID};
pub use provider_account::{
    account_id_for, default_account_for, defaults_of, endpoints_for, preset, presets,
    unclaimed_account_id, PresetEndpoint, ProviderAccount, ProviderAccountError, ProviderEndpoints,
    ProviderPreset, WireProtocol, META_DEFAULT_FOR,
};
pub use resolver::{resolve_account, AccountResolution};
pub use vault_records::{
    open_vault_of, records_of, refusal_for_closed, refusal_of, stamp_account_identity,
    AccountsError,
};
