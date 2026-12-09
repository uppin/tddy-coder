//! The daemon's host prompts as the loader's operator (`#key-unlock` 1/7).

use async_trait::async_trait;
use tddy_ssh_key::{AskpassOutcome, OperatorPassphrase, PassphraseRequest};

use super::AskpassEndpoint;

/// Raises an `SshKeyPassphrase` prompt only `request.operator` is shown, lives for
/// `request.wait.ttl()` (120 s at a start, 600 s mid-session), and decrypts the answer.
/// `request.context` stops here in this change: the registry stores it nowhere.
#[async_trait]
impl OperatorPassphrase for AskpassEndpoint {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        // TODO(agent-key-loader): implement — the prompt's lifetime is the request's wait, not the
        // fixed `PROMPT_TTL`.
        let _ = request;
        todo!("agent-key-loader: AskpassEndpoint as OperatorPassphrase")
    }
}
