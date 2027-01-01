//! Family D — [`tddy_projects_api::api::ProjectHandler`], answered by [`ProjectRpcHandler`].

use async_trait::async_trait;
use tddy_projects_api::api::ProjectHandler;
use tddy_rpc::{Request, Response, Status};

use super::ProjectRpcHandler;

#[async_trait]
impl ProjectHandler for ProjectRpcHandler {
    async fn list_projects(
        &self,
        request: Request<tddy_service_interface::proto::project::ListProjectsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::ListProjectsResponse>, Status>
    {
        self.list_projects_at_project_coordinate(request).await
    }

    async fn create_project(
        &self,
        request: Request<tddy_service_interface::proto::project::CreateProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::CreateProjectResponse>, Status>
    {
        self.create_project_at_project_coordinate(request).await
    }

    async fn add_project_to_host(
        &self,
        request: Request<tddy_service_interface::proto::project::AddProjectToHostRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::AddProjectToHostResponse>, Status>
    {
        self.add_project_to_host_at_project_coordinate(request)
            .await
    }

    async fn list_project_branches(
        &self,
        request: Request<tddy_service_interface::proto::project::ListProjectBranchesRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::ListProjectBranchesResponse>, Status>
    {
        self.list_project_branches_at_project_coordinate(request)
            .await
    }

    async fn set_project_default_branch(
        &self,
        request: Request<tddy_service_interface::proto::project::SetProjectDefaultBranchRequest>,
    ) -> Result<
        Response<tddy_service_interface::proto::project::SetProjectDefaultBranchResponse>,
        Status,
    > {
        self.set_project_default_branch_at_project_coordinate(request)
            .await
    }

    async fn set_project_accounts(
        &self,
        request: Request<tddy_service_interface::proto::project::SetProjectAccountsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::SetProjectAccountsResponse>, Status>
    {
        self.set_project_accounts_at_project_coordinate(request)
            .await
    }

    async fn set_project_orchestrator_defaults(
        &self,
        request: Request<
            tddy_service_interface::proto::project::SetProjectOrchestratorDefaultsRequest,
        >,
    ) -> Result<
        Response<tddy_service_interface::proto::project::SetProjectOrchestratorDefaultsResponse>,
        Status,
    > {
        self.set_project_orchestrator_defaults_at_project_coordinate(request)
            .await
    }

    async fn update_project(
        &self,
        request: Request<tddy_service_interface::proto::project::UpdateProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::UpdateProjectResponse>, Status>
    {
        self.update_project_at_project_coordinate(request).await
    }

    async fn delete_project(
        &self,
        request: Request<tddy_service_interface::proto::project::DeleteProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::DeleteProjectResponse>, Status>
    {
        self.delete_project_at_project_coordinate(request).await
    }

    async fn restore_project(
        &self,
        request: Request<tddy_service_interface::proto::project::RestoreProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::RestoreProjectResponse>, Status>
    {
        self.restore_project_at_project_coordinate(request).await
    }

    async fn list_pending_waits(
        &self,
        request: Request<tddy_service_interface::proto::project::ListPendingWaitsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::ListPendingWaitsResponse>, Status>
    {
        self.list_pending_waits_at_project_coordinate(request).await
    }

    async fn cancel_pending_wait(
        &self,
        request: Request<tddy_service_interface::proto::project::CancelPendingWaitRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::CancelPendingWaitResponse>, Status>
    {
        self.cancel_pending_wait_at_project_coordinate(request)
            .await
    }

    async fn list_project_automations(
        &self,
        request: Request<tddy_service_interface::proto::project::ListProjectAutomationsRequest>,
    ) -> Result<
        Response<tddy_service_interface::proto::project::ListProjectAutomationsResponse>,
        Status,
    > {
        self.list_project_automations_at_project_coordinate(request)
            .await
    }
}
