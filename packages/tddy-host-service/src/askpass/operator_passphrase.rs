//! The daemon's host prompts as the loader's operator (`#key-unlock` 1/7).

use async_trait::async_trait;
use tddy_ssh_key_api::api::{AskpassOutcome, OperatorPassphrase, PassphraseRequest};

use super::AskpassEndpoint;
use crate::host_prompts::{PromptAbout, PromptIssue, PromptKind};
use crate::host_registry::now_unix_ms;

/// Raises an `SshKeyPassphrase` prompt only `request.operator` is shown, lives for
/// `request.wait.ttl()` (120 s at a start, 600 s mid-session, or what a start has left of its
/// deadline), and decrypts the answer. The prompt is withdrawn if this ask is dropped unanswered.
#[async_trait]
impl OperatorPassphrase for AskpassEndpoint {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        let prompt = self.core.prompts.issue_with(PromptIssue {
            issued_for: request.operator,
            kind: PromptKind::SshKeyPassphrase,
            subject: request.subject,
            ttl: request.wait.ttl(),
            // The registry keeps it with the prompt, so the inbox can say which session it is for.
            context: Some(&PromptAbout::from(request.context)),
            now_unix_ms: now_unix_ms(),
        });
        // The request's own wait is the bound: the prompt lives exactly as long as the loader's
        // `PromptWait` says, and the endpoint's answer window caps only the fixed-lifetime
        // direct ask.
        self.core.answer_of(prompt, None).await
    }
}
