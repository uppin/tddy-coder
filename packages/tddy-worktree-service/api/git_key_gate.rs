//! The port that makes the SSH key of a daemon-run git operation usable (`#key-unlock` 5/7).

use async_trait::async_trait;
use tddy_ssh_key_api::api::{KeyOperation, PromptWait, SshDestination};

/// Who may be asked for a locked key's passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAsking {
    /// The GitHub user whose call this is, about `session_id` (none for a host-level operation),
    /// for `operation`, waiting `wait`.
    Caller {
        operator: String,
        session_id: Option<String>,
        operation: KeyOperation,
        wait: PromptWait,
    },
    /// Nobody: the operation started without a caller who could answer.
    Nobody,
}

/// Makes the SSH key for a destination usable on the daemon host, as `os_user`.
#[async_trait]
pub trait GitKeyGate: Send + Sync {
    /// `Ok` once ssh to `destination` can authenticate without asking; `Err` with the refusal —
    /// the key, the host and the fix, never a secret.
    async fn settle(
        &self,
        os_user: &str,
        destination: &SshDestination,
        asking: KeyAsking,
    ) -> Result<(), String>;
}
