//! What a host prompt is about, whichever kind it is (`#vault-prompt` 3/5).
//!
//! The registry used to carry the key loader's [`tddy_ssh_key_api::api::PromptContext`]: a session and a
//! [`tddy_ssh_key_api::api::KeyOperation`]. The vault passphrase prompt is about a session and a
//! [`tddy_accounts_api::api::VaultOperation`] instead, so the context is kind-agnostic now — one shape with
//! the operation as an enum — and both prompt kinds convert into it.

use tddy_accounts_api::api::VaultOperation;
use tddy_ssh_key_api::api::{KeyOperation, PromptContext};

/// Which session a prompt belongs to, and what it holds up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptAbout {
    /// The session whose inbox shows the prompt; `None` for a host-level prompt (the Hosts
    /// screen's add-key, a desktop's credentials) or a start at the New-session form.
    pub session_id: Option<String>,
    pub operation: PromptOperation,
    /// What the operator calls the daemon raising the prompt; `None` for a key prompt, whose
    /// texts name the key instead. A vault prompt's notice names its vault "on" this.
    pub daemon_label: Option<String>,
}

/// What a prompt holds up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptOperation {
    /// A key operation (`#key-unlock`).
    Key(KeyOperation),
    /// A vault operation (`#vault-prompt` 3/5).
    Vault(VaultOperation),
}

impl From<&PromptContext> for PromptAbout {
    fn from(context: &PromptContext) -> Self {
        Self {
            session_id: context.session_id.clone(),
            operation: PromptOperation::Key(context.operation),
            daemon_label: None,
        }
    }
}
