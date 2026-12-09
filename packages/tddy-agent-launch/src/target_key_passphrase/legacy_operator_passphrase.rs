use async_trait::async_trait;
use tddy_host_service::askpass::AskpassEndpoint;

use tddy_host_service::askpass::AskpassOutcome;

/// Who answers for a target key's passphrase: the operator whose start or resume it is.
#[async_trait]
pub trait OperatorPassphrase: Send + Sync {
    /// Ask `operator` (a GitHub user) for the passphrase of `subject`, and wait for the answer.
    async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome;
}

/// The daemon's askpass endpoint asks through its host prompts (`AskpassEndpoint::ask_operator`).
#[async_trait]
impl OperatorPassphrase for AskpassEndpoint {
    async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome {
        self.ask_operator(operator, subject).await
    }
}
