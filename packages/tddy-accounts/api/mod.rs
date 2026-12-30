//! The interface of `tddy-accounts`: what asking a vault's owner for its passphrase means, the
//! [`VaultPassphraseAsker`] port, and the refusal a gate answers with. No vault is opened here.

pub use vault_gate::{
    VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout, VaultPrompting,
    VaultRefusal, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};

mod vault_gate;
