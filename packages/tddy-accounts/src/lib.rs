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
mod linking;
mod provider_account;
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
pub use linking::{
    record_for_link, removal_allowed, stamped_record, AccountLinker, LinkChallenge, LinkError,
    LinkProgress, LinkedAccountStore, RemovalRefusal,
};
pub use provider_account::{
    ProviderAccountDefaults, ProviderAccountStore, ProviderModelProbe, RouteSupport,
};
pub use service::{build_accounts_entry, AccountsServiceImpl, Clock};
pub use store::{AccountStore, AccountsError};
pub use sync_status::SyncStatusSource;
pub use tddy_accounts_api::api;
pub use vault_gate::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting, VaultRefusal, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};
pub use vault_store::{refusal_of, SessionSubjectResolver, SessionVaultAccountStore};
