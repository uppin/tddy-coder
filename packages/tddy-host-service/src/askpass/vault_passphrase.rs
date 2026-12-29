//! The daemon's host prompts as the vault gate's asker (`#vault-prompt` 3/5).

use async_trait::async_trait;
use tddy_accounts_api::api::{VaultPassphraseAsker, VaultPassphraseRequest};
use tddy_ssh_key_api::api::AskpassOutcome;

use super::AskpassEndpoint;
use crate::host_prompts::{PromptAbout, PromptIssue, PromptKind, PromptOperation};
use crate::host_registry::now_unix_ms;

/// Raises a `VaultPassphrase` prompt only `request.operator` is shown, naming their vault and this
/// daemon (and, from the second attempt, that the last answer did not open it), about the session
/// and operation `request.about` names, living for `request.wait.ttl()`. The answer comes back in
/// plaintext through the operator prompt store; the prompt is withdrawn if this ask is dropped
/// unanswered.
#[async_trait]
impl VaultPassphraseAsker for AskpassEndpoint {
    async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        let subject = if request.attempt <= 1 {
            format!(
                "{}'s credential vault on {}",
                request.operator, request.daemon_label
            )
        } else {
            format!(
                "that passphrase did not open {}'s credential vault on {}",
                request.operator, request.daemon_label
            )
        };
        let about = PromptAbout {
            session_id: request.about.session_id.clone(),
            operation: PromptOperation::Vault(request.about.operation),
            daemon_label: Some(request.daemon_label.to_string()),
        };
        let prompt = self.core.prompts.issue_with(PromptIssue {
            issued_for: request.operator,
            kind: PromptKind::VaultPassphrase,
            subject: &subject,
            ttl: request.wait.ttl(),
            // The registry keeps it with the prompt, so the inbox can say which session it is for.
            context: Some(&about),
            now_unix_ms: now_unix_ms(),
        });
        // The request's own wait is the bound: the prompt lives exactly as long as the gate's
        // `PromptWait` says, and the endpoint's answer window caps only the fixed-lifetime
        // direct ask.
        self.core.answer_of(prompt, None).await
    }
}
