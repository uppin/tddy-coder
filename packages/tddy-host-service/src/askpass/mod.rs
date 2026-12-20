//! The daemon's end of a key passphrase: the prompt, the wait and the decrypt.
//!
//! The session's GitHub user is asked through the host prompts (`PromptKind::SshKeyPassphrase`),
//! the browser's RSA-OAEP-encrypted answer is decrypted with the host's private key, and the
//! plaintext is handed to the key loader — which runs `ssh-add` with it on the askpass helper's
//! stdin, so no ssh process is ever given it. Since `#key-unlock` 1/7 there is no loopback route:
//! the loader carries the passphrase itself.
//!
//! * [`endpoint`] — [`AskpassEndpoint`], the prompt asker.
//! * [`outcome`] — what an ask ends as, re-exported from `tddy-ssh-key`.
//! * [`operator_passphrase`] — the endpoint as the loader's [`OperatorPassphrase`].

mod endpoint;
mod operator_passphrase;
// The vault passphrase asker a session start's vault gate asks through (#vault-prompt 3/5).
mod outcome;
mod vault_passphrase;

pub use endpoint::AskpassEndpoint;
pub use outcome::{AskpassOutcome, Passphrase};
