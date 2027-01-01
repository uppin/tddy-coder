//! The interface of `tddy-accounts`: what asking a vault's owner for its passphrase means, the
//! [`VaultPassphraseAsker`] port, the [`VaultGate`] port an operation passes, and the refusal it
//! answers with; and [`SessionSubjectResolver`], whose vault a session token may open. No vault is
//! opened here.

pub use session_subject::SessionSubjectResolver;
pub use vault_gate::{
    VaultGate, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting, VaultRefusal, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};

mod session_subject;
mod vault_gate;
