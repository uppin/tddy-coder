//! Family D — the operator's read-only view of a project's automations (`#automations` 4/4):
//! every automation the project's orchestrators keep on this host, with its run state, for the
//! Work queue pane's Automations section. Local to this host, like the store it reads.

use std::sync::Arc;

use tddy_automations_api::api::host_automations::HostAutomations;
use tddy_automations_api::api::model::{ProjectScope, RunOutcome, SkipReason};
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::project::{
    AutomationLastRun, AutomationPendingRun, ListProjectAutomationsRequest,
    ListProjectAutomationsResponse, ProjectAutomation,
};

use super::ProjectRpcHandler;

impl ProjectRpcHandler {
    /// This host's automations, or why it keeps none.
    fn automations(&self) -> Result<Arc<dyn HostAutomations>, Status> {
        self.automations
            .clone()
            .ok_or_else(|| Status::failed_precondition("this host keeps no automations"))
    }

    pub(crate) async fn list_project_automations_at_project_coordinate(
        &self,
        request: Request<ListProjectAutomationsRequest>,
    ) -> Result<Response<ListProjectAutomationsResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.os_user_of(&req.session_token)?;
        let store = self.automations()?;
        let scope = ProjectScope {
            project_id: req.project_id,
            os_user,
        };
        let automations = store
            .list(&scope)
            .into_iter()
            .map(|automation| ProjectAutomation {
                automation_id: automation.automation_id,
                name: automation.name,
                enabled: automation.enabled,
                trigger_summary: automation.trigger.summary(),
                action_summary: automation.action.summary(),
                target_session_id: automation.action.target_session_id().to_string(),
                created_by_session_id: automation.created_by_session_id,
                next_run_at_unix_ms: automation.state.next_run_at_unix_ms,
                last_run: automation.state.last_run.map(|run| AutomationLastRun {
                    at_unix_ms: run.at_unix_ms,
                    outcome: outcome_name(&run.outcome).to_string(),
                    detail: outcome_detail(&run.outcome).to_string(),
                }),
                pending: automation
                    .state
                    .pending
                    .map(|pending| AutomationPendingRun {
                        since_unix_ms: pending.since_unix_ms,
                        waiting_for_session_id: automation.action.target_session_id().to_string(),
                    }),
            })
            .collect();
        Ok(Response::new(ListProjectAutomationsResponse {
            automations,
        }))
    }
}

/// The outcome as the wire names it: `delivered`, `failed`, `skipped` or `coalesced`.
fn outcome_name(outcome: &RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Delivered => "delivered",
        RunOutcome::Failed { .. } => "failed",
        RunOutcome::Skipped { .. } => "skipped",
        RunOutcome::Coalesced => "coalesced",
    }
}

/// The refusal of a failed run, the reason of a skipped one; empty otherwise.
fn outcome_detail(outcome: &RunOutcome) -> &str {
    match outcome {
        RunOutcome::Failed { error } => error,
        RunOutcome::Skipped { reason } => match reason {
            SkipReason::TargetStopped => "target_stopped",
            SkipReason::AlreadyRunning => "already_running",
        },
        RunOutcome::Delivered | RunOutcome::Coalesced => "",
    }
}
