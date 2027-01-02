//! `ListCrossHostGrants` and `RevokeCrossHostGrant` (`#remote-deploy` 1/9): the operator's view of
//! the cross-host grants this host holds, and their Revoke.

use super::HostServiceImpl;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    ListCrossHostGrantsRequest, ListCrossHostGrantsResponse, RevokeCrossHostGrantRequest,
    RevokeCrossHostGrantResponse,
};

impl HostServiceImpl {
    /// Body of [`HostService::list_cross_host_grants`]; the trait method delegates here.
    pub(crate) async fn list_cross_host_grants_impl(
        &self,
        request: Request<ListCrossHostGrantsRequest>,
    ) -> Result<Response<ListCrossHostGrantsResponse>, Status> {
        // TODO(cross-host-approval): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.cross_host_approvals);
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
        let _ = (request, &self.cross_host_approvals);
        Err(Status::unimplemented(
            "RevokeCrossHostGrant: TODO(cross-host-approval)",
        ))
    }
}
