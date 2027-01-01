//! Family D — the operator's view of a project's pending waits (`docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md`):
//! every `WaitSessionWatchEvents` stream an orchestrator of the project on this host holds open,
//! listed and cancellable from the web. Local to this host: a wait is listed on the daemon the
//! watching orchestrator runs on, beside the stream lease it describes.

use std::sync::Arc;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::project::{
    CancelPendingWaitRequest, CancelPendingWaitResponse, ListPendingWaitsRequest,
    ListPendingWaitsResponse, PendingWait,
};
use tddy_session_activity_api::api::session_inbox::SessionFollowing;

use super::ProjectRpcHandler;

impl ProjectRpcHandler {
    /// The session watches this host keeps, or why it keeps none.
    fn watches(&self) -> Result<Arc<dyn SessionFollowing>, Status> {
        self.session_watches
            .clone()
            .ok_or_else(|| Status::failed_precondition("this host keeps no session watches"))
    }

    /// The OS user `session_token` maps to, as every project RPC resolves its caller.
    pub(super) fn os_user_of(&self, session_token: &str) -> Result<String, Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        self.config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))
    }

    pub(crate) async fn list_pending_waits_at_project_coordinate(
        &self,
        request: Request<ListPendingWaitsRequest>,
    ) -> Result<Response<ListPendingWaitsResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.os_user_of(&req.session_token)?;
        let watches = self.watches()?;
        let waits = watches
            .pending_waits_in_project(&req.project_id, tddy_daemon_kernel_api::api::now_unix_ms())
            .into_iter()
            .filter(|wait| wait.owner.os_user == os_user)
            .map(|wait| PendingWait {
                wait_id: wait.wait_id,
                owner_session_id: wait.owner.session_id,
                os_user: wait.owner.os_user,
                watch_ids: wait.scope.watch_ids,
                session_ids: wait.scope.session_ids,
                kinds: wait
                    .scope
                    .kinds
                    .iter()
                    .map(|kind| kind.as_str().to_string())
                    .collect(),
                started_at_unix_ms: wait.started_at_unix_ms,
                deadline_unix_ms: wait.deadline_unix_ms,
            })
            .collect();
        Ok(Response::new(ListPendingWaitsResponse { waits }))
    }

    pub(crate) async fn cancel_pending_wait_at_project_coordinate(
        &self,
        request: Request<CancelPendingWaitRequest>,
    ) -> Result<Response<CancelPendingWaitResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.os_user_of(&req.session_token)?;
        let watches = self.watches()?;
        watches
            .cancel_wait(
                &req.project_id,
                &req.wait_id,
                &os_user,
                tddy_daemon_kernel_api::api::now_unix_ms(),
            )
            .map_err(|refusal| Status::failed_precondition(refusal.to_string()))?;
        Ok(Response::new(CancelPendingWaitResponse { cancelled: true }))
    }
}
