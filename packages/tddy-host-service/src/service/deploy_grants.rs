//! `GrantDeployProfile`, `ListCrossHostGrants` and `RevokeCrossHostGrant` (`#remote-deploy` 1/8):
//! the grants this host holds for its deployment profiles, as the operator (and an orchestrator
//! assigning profiles) sees them.

use super::HostServiceImpl;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    GrantDeployProfileRequest, GrantDeployProfileResponse, ListCrossHostGrantsRequest,
    ListCrossHostGrantsResponse, RevokeCrossHostGrantRequest, RevokeCrossHostGrantResponse,
};

impl HostServiceImpl {
    /// Body of [`HostService::grant_deploy_profile`]; the trait method delegates here.
    pub(crate) async fn grant_deploy_profile_impl(
        &self,
        request: Request<GrantDeployProfileRequest>,
    ) -> Result<Response<GrantDeployProfileResponse>, Status> {
        // TODO(cross-host-approval): implement — granted by the caller (the operator, or the
        // orchestrator session the token names), routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_grants);
        Err(Status::unimplemented(
            "GrantDeployProfile: TODO(cross-host-approval)",
        ))
    }

    /// Body of [`HostService::list_cross_host_grants`]; the trait method delegates here.
    pub(crate) async fn list_cross_host_grants_impl(
        &self,
        request: Request<ListCrossHostGrantsRequest>,
    ) -> Result<Response<ListCrossHostGrantsResponse>, Status> {
        // TODO(cross-host-approval): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_grants);
        Err(Status::unimplemented(
            "ListCrossHostGrants: TODO(cross-host-approval)",
        ))
    }

    /// Body of [`HostService::revoke_cross_host_grant`]; the trait method delegates here.
    pub(crate) async fn revoke_cross_host_grant_impl(
        &self,
        request: Request<RevokeCrossHostGrantRequest>,
    ) -> Result<Response<RevokeCrossHostGrantResponse>, Status> {
        // TODO(cross-host-approval): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_grants);
        Err(Status::unimplemented(
            "RevokeCrossHostGrant: TODO(cross-host-approval)",
        ))
    }
}
