//! What an ask for a key passphrase ends as.
//!
//! [`Passphrase`] and [`AskpassOutcome`] live in `tddy-ssh-key` (re-exported from here), so the
//! crates below this one can name a prompt's answer.

pub use tddy_ssh_key_api::api::{AskpassOutcome, Passphrase};
