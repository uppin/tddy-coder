//! `ListSessionDeployProfiles` and `SetSessionDeployProfiles` (`#remote-deploy` 4/8): the
//! deployment profiles a session on this host may use, over the `AssignmentStore` port. Operator
//! only. The grant behind each entry is issued by the profile's own host (n1); this host only
//! records the list.

use super::HostServiceImpl;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    ListSessionDeployProfilesRequest, ListSessionDeployProfilesResponse,
    SetSessionDeployProfilesRequest, SetSessionDeployProfilesResponse,
};

impl HostServiceImpl {
    /// Body of [`HostService::list_session_deploy_profiles`]; the trait method delegates here.
    pub(crate) async fn list_session_deploy_profiles_impl(
        &self,
        request: Request<ListSessionDeployProfilesRequest>,
    ) -> Result<Response<ListSessionDeployProfilesResponse>, Status> {
        // TODO(session-assignment): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_assignments);
        Err(Status::unimplemented(
            "ListSessionDeployProfiles: TODO(session-assignment)",
        ))
    }

    /// Body of [`HostService::set_session_deploy_profiles`]; the trait method delegates here.
    pub(crate) async fn set_session_deploy_profiles_impl(
        &self,
        request: Request<SetSessionDeployProfilesRequest>,
    ) -> Result<Response<SetSessionDeployProfilesResponse>, Status> {
        // TODO(session-assignment): implement — operator only; an id that is not a plain name is
        // `invalid_argument`.
        let _ = (request, &self.deploy_assignments);
        Err(Status::unimplemented(
            "SetSessionDeployProfiles: TODO(session-assignment)",
        ))
    }
}
