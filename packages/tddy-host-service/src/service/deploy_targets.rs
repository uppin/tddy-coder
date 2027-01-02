//! `ListDeployTargets` (`#remote-deploy` 2/9): what this host can be deployed to.

use super::HostServiceImpl;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{ListDeployTargetsRequest, ListDeployTargetsResponse};

impl HostServiceImpl {
    /// Body of [`HostService::list_deploy_targets`]; the trait method delegates here.
    pub(crate) async fn list_deploy_targets_impl(
        &self,
        request: Request<ListDeployTargetsRequest>,
    ) -> Result<Response<ListDeployTargetsResponse>, Status> {
        // TODO(deploy-targets): implement — routed by `daemon_instance_id`, answered from
        // `self.deploy_targets`.
        let _ = (request, &self.deploy_targets);
        Err(Status::unimplemented(
            "ListDeployTargets: TODO(deploy-targets)",
        ))
    }
}
