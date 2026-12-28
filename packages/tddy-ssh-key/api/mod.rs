//! The interface of `tddy-ssh-key`: where a key is going, how it is loaded and for how long, what
//! asking the operator for its passphrase means, why a key cannot be used, and the
//! [`KeySettler`] port. No loader, no probe, no I/O.

pub use key::{GitKey, KeyLoading, KeyRefusal, KeySite, SshDestination};
pub use lifetime::KeyLifetime;
pub use outcome::{AskpassOutcome, Passphrase};
pub use prompt::{
    KeyOperation, KeyPrompting, OperatorPassphrase, PassphraseRequest, PromptContext, PromptWait,
    MAX_PASSPHRASE_TRIES,
};
pub use settler::KeySettler;

mod key;
mod lifetime;
mod outcome;
mod prompt;
mod settler;
