//! The rules that turn vault records into an identity or a provider account.
//!
//! Everything here answers from its arguments: no store, no clock, no I/O. The vault, the linking
//! flow and `accounts.AccountsService` are `tddy-accounts`'s.

mod identity;
mod linking;
pub mod local_gh;
mod provider_account;
mod resolver;

pub use identity::{
    acting_identity, acting_token, git_identity_of, ActingIdentity, ActingToken, GitIdentity,
    IdentityError, PROVIDER_GITHUB,
};
pub use linking::{LinkedIdentity, META_SUBJECT, META_SUBJECT_ID};
pub use provider_account::{
    account_id_for, default_account_for, defaults_of, endpoints_for, preset, presets,
    unclaimed_account_id, PresetEndpoint, ProviderAccount, ProviderAccountError, ProviderEndpoints,
    ProviderPreset, WireProtocol, META_DEFAULT_FOR,
};
pub use resolver::{resolve_account, AccountResolution};
