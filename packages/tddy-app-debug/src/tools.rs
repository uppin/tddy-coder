//! [`AppDebugTools`] over one [`AppDebug`]: each method is one call on the gate, the pump, the
//! session source or the eval.

use async_trait::async_trait;
use tddy_app_debug_api::api::admission::{Admitted, ToolCall};
use tddy_app_debug_api::api::audit_outcome::AuditOutcome;
use tddy_app_debug_api::api::refusal::Refusal;
use tddy_app_debug_api::api::tools::AppDebugTools;
use tddy_app_debug_api::api::window::{EvalCall, Outgoing, WindowAnswer, WindowInfo};

use crate::AppDebug;

#[async_trait]
impl AppDebugTools for AppDebug {
    async fn offers(&self, session_token: &str, session_id: &str) -> bool {
        self.gate().offers(session_token, session_id).await
    }

    async fn decide(&self, call: &ToolCall) -> Result<Admitted, Refusal> {
        self.gate().decide(call).await
    }

    fn finish(
        &self,
        admitted: &Admitted,
        outcome: AuditOutcome,
        result_json: &str,
    ) -> Result<(), Refusal> {
        self.gate().finish(admitted, outcome, result_json)
    }

    fn windows_for(&self, admitted: &Admitted) -> Vec<WindowInfo> {
        self.gate().windows_for(admitted)
    }

    async fn ask(&self, outgoing: Outgoing) -> Result<WindowAnswer, Refusal> {
        self.pump().send(outgoing).await
    }

    fn session_name(&self, admitted: &Admitted) -> Option<String> {
        self.sessions()
            .session(&admitted.caller.os_user, &admitted.grant.session_id)
            .map(|facts| facts.name)
    }

    async fn run_eval(
        &self,
        admitted: &Admitted,
        call: EvalCall,
    ) -> Result<Result<String, String>, Refusal> {
        crate::eval::run_eval(self, admitted, call).await
    }
}
