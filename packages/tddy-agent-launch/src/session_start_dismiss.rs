//! `DismissSessionStart` (`#start-tab` 3/8): remove a start that ended without a session — failed or
//! cancelled — from its owner's session list.
//!
//! A start is its kept start task (`start_task_log`); dismissing it forgets that task, record and
//! all, and nudges the owner's list feed so every open list drops it.

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::session::{DismissSessionStartRequest, DismissSessionStartResponse};

use crate::launch_ports::LaunchSessions;

impl LaunchSessions {
    /// Resolves the caller's OS user, then: an unknown task or one that is not a session start is
    /// `NOT_FOUND` (naming it), another user's start `PERMISSION_DENIED`, a running one
    /// `FAILED_PRECONDITION` ("the start is still running — cancel it first"); otherwise the task is
    /// forgotten and the caller's feed nudged.
    pub async fn dismiss_session_start_at_session_coordinate(
        &self,
        request: Request<DismissSessionStartRequest>,
    ) -> Result<Response<DismissSessionStartResponse>, Status> {
        // TODO(list-starts): implement.
        let _ = request;
        Err(Status::unimplemented(
            "DismissSessionStart is not implemented yet",
        ))
    }
}
