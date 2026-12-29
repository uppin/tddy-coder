//! `accounts.AccountsService` — what a person can see and curate in a daemon's credential store.
//!
//! Sits above the vault `tddy-credentials` seals and below the `/accounts` screen. Three methods
//! **show and curate** what already exists; two more add another account, and they are here rather
//! than beside the login flow for the reason [`linking`] exists: completing a login *is* becoming
//! that person, so the flow that adds a credential must not be the flow that establishes identity.
//!
//! One provider's authorization dance is implemented behind [`AccountLinker`]; each further
//! provider is its own work, because each has its own failure modes.
//!
//! **No response this crate produces carries a secret.** `accounts.proto` enforces that by message
//! shape — there is no secret field to fill — and [`AccountSummary::has_secret`] is the one bit a
//! screen needs to tell a linked account from a stale row.
//!
//! [`AccountSummary::has_secret`]: tddy_service_interface::proto::accounts::AccountSummary::has_secret
//! [`linking`]: crate::linking

mod attempts;
mod coder_account;
mod deadline;
mod identity;
mod linking;
pub mod local_gh;
mod provider_account;
mod resolver;
mod service;
mod store;
mod sync_status;
pub mod vault_gate;
mod vault_store;

pub use coder_account::{
    CoderAccount, CoderAccountError, CoderAccounts, CoderCredentials, CoderDeploymentProbe,
    CoderDeploymentUrl, CoderProbeError, CoderUser, CODER_PROVIDER,
};
pub use deadline::{deadline_after, forget_expired, is_past};
pub use identity::{
    acting_identity, acting_token, git_identity_of, ActingIdentity, ActingToken, GitIdentity,
    IdentityError, PROVIDER_GITHUB,
};
pub use linking::{
    record_for_link, removal_allowed, stamped_record, AccountLinker, LinkChallenge, LinkError,
    LinkProgress, LinkedAccountStore, LinkedIdentity, RemovalRefusal, META_SUBJECT,
    META_SUBJECT_ID,
};
pub use provider_account::{
    account_id_for, default_account_for, defaults_of, endpoints_for, preset, presets,
    unclaimed_account_id, PresetEndpoint, ProviderAccount, ProviderAccountDefaults,
    ProviderAccountError, ProviderAccountStore, ProviderEndpoints, ProviderModelProbe,
    ProviderPreset, RouteSupport, WireProtocol, META_DEFAULT_FOR,
};
pub use resolver::{resolve_account, AccountResolution};
pub use service::{build_accounts_entry, AccountsServiceImpl, Clock};
pub use store::{AccountStore, AccountsError};
pub use sync_status::SyncStatusSource;
pub use tddy_accounts_api::api;
pub use vault_gate::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting, VaultRefusal, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};
pub use vault_store::{refusal_of, SessionSubjectResolver, SessionVaultAccountStore};
