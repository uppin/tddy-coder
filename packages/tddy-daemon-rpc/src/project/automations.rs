//! Family D — the operator's read-only view of a project's automations (`#automations` 4/4):
//! every automation the project's orchestrators keep on this host, with its run state, for the
//! Work queue pane's Automations section. Local to this host, like the store it reads.

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::project::{ListProjectAutomationsRequest, ListProjectAutomationsResponse};

use super::ProjectRpcHandler;

impl ProjectRpcHandler {
    pub(crate) async fn list_project_automations_at_project_coordinate(
        &self,
        request: Request<ListProjectAutomationsRequest>,
    ) -> Result<Response<ListProjectAutomationsResponse>, Status> {
        let _ = (request, &self.automations);
        // TODO(web-list): implement
        Err(Status::unimplemented("ListProjectAutomations"))
    }
}
