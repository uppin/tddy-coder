//! The port the exec-tool handler is given the app debug tools through.

use async_trait::async_trait;

use super::admission::{Admitted, ToolCall};
use super::audit_outcome::AuditOutcome;
use super::refusal::Refusal;
use super::window::{EvalCall, Outgoing, WindowAnswer, WindowInfo};

/// The app debug tools of one daemon, as the handler that serves their calls uses them.
#[async_trait]
pub trait AppDebugTools: Send + Sync {
    /// Whether the tools are offered to `session_id` for the holder of `session_token`. Not audited.
    async fn offers(&self, session_token: &str, session_id: &str) -> bool;

    /// Decide `call`, writing its `requested` record first and a `refused` one when it is not
    /// admitted.
    async fn decide(&self, call: &ToolCall) -> Result<Admitted, Refusal>;

    /// Record how an admitted call ended.
    fn finish(
        &self,
        admitted: &Admitted,
        outcome: AuditOutcome,
        result_json: &str,
    ) -> Result<(), Refusal>;

    /// The windows an admitted call may see.
    fn windows_for(&self, admitted: &Admitted) -> Vec<WindowInfo>;

    /// Ask an attached window and wait for its answer. Audits every refusal it makes itself.
    async fn ask(&self, outgoing: Outgoing) -> Result<WindowAnswer, Refusal>;

    /// The display name of the admitted call's session, when its caller holds the session.
    fn session_name(&self, admitted: &Admitted) -> Option<String>;

    /// Ask the operator, then run the script in the window: its settled value, or the script's own
    /// error.
    async fn run_eval(
        &self,
        admitted: &Admitted,
        call: EvalCall,
    ) -> Result<Result<String, String>, Refusal>;
}
