//! `DismissSessionStart` (`#start-tab` 3/8): remove a start that ended without a session — failed or
//! cancelled — from its owner's session list.
//!
//! A start is its kept start task (`start_task_log`); dismissing it forgets that task, record and
//! all, and nudges the owner's list feed so every open list drops it.

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::{
    DismissSessionStartRequest, DismissSessionStartResponse,
};

use crate::launch_ports::LaunchSessions;
use crate::session_list_starts::START_TASK_KIND;
use crate::start_task_log::START_LABEL_OS_USER;

impl LaunchSessions {
    /// Resolves the caller's OS user, then: an unknown task or one that is not a session start is
    /// `NOT_FOUND` (naming it), another user's start `PERMISSION_DENIED`, a running one
    /// `FAILED_PRECONDITION` ("the start is still running — cancel it first"); otherwise the task is
    /// forgotten and the caller's feed nudged.
    pub async fn dismiss_session_start_at_session_coordinate(
        &self,
        request: Request<DismissSessionStartRequest>,
    ) -> Result<Response<DismissSessionStartResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.os_user_for_token(&req.session_token)?;
        let handle = self
            .task_registry
            .get_by_str(&req.task_id)
            .await
            .filter(|handle| handle.kind == START_TASK_KIND)
            .ok_or_else(|| Status::not_found(format!("no session start {}", req.task_id)))?;
        if handle.labels().get(START_LABEL_OS_USER) != Some(os_user.as_str()) {
            return Err(Status::permission_denied(
                "the start belongs to another user",
            ));
        }
        if !handle.status().is_terminal() {
            return Err(Status::failed_precondition(
                "the start is still running — cancel it first",
            ));
        }
        self.task_registry
            .forget(&handle.id)
            .await
            .map_err(|error| Status::internal(format!("forgetting the start failed: {error}")))?;
        if let Some(feed) = self.session_list_feeds.get(&os_user) {
            feed.nudge();
        }
        Ok(Response::new(DismissSessionStartResponse {}))
    }
}
