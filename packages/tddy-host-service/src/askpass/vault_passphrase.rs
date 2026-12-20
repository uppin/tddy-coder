//! The daemon's host prompts as the vault gate's asker (`#vault-prompt` 3/5).

use async_trait::async_trait;
use tddy_accounts::{VaultPassphraseAsker, VaultPassphraseRequest};
use tddy_ssh_key::AskpassOutcome;

use super::AskpassEndpoint;

/// Raises a `VaultPassphrase` prompt only `request.operator` is shown, naming their vault and this
/// daemon (and, from the second attempt, that the last answer did not open it), about the session
/// and operation `request.about` names, living for `request.wait.ttl()`. The answer comes back in
/// plaintext through the operator prompt store; the prompt is withdrawn if this ask is dropped
/// unanswered.
#[async_trait]
impl VaultPassphraseAsker for AskpassEndpoint {
    async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        let _ = request;
        todo!("TODO(vault-unlock-gate): issue a VaultPassphrase prompt and await its answer")
    }
}
