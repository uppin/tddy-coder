//! `ListDeployProfiles`, `GetDeployProfile`, `PutDeployProfile` and `DeleteDeployProfile`
//! (`#remote-deploy` 2/8): the operator's view of the deployment profiles this daemon owns, over
//! the `ProfileStore` port. Operator only — a profile is a command on this host.

use super::HostServiceImpl;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    DeleteDeployProfileRequest, DeleteDeployProfileResponse, GetDeployProfileRequest,
    GetDeployProfileResponse, ListDeployProfilesRequest, ListDeployProfilesResponse,
    PutDeployProfileRequest, PutDeployProfileResponse,
};

impl HostServiceImpl {
    /// Body of [`HostService::list_deploy_profiles`]; the trait method delegates here.
    pub(crate) async fn list_deploy_profiles_impl(
        &self,
        request: Request<ListDeployProfilesRequest>,
    ) -> Result<Response<ListDeployProfilesResponse>, Status> {
        // TODO(profile-store): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_profiles);
        Err(Status::unimplemented(
            "ListDeployProfiles: TODO(profile-store)",
        ))
    }

    /// Body of [`HostService::get_deploy_profile`]; the trait method delegates here.
    pub(crate) async fn get_deploy_profile_impl(
        &self,
        request: Request<GetDeployProfileRequest>,
    ) -> Result<Response<GetDeployProfileResponse>, Status> {
        // TODO(profile-store): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_profiles);
        Err(Status::unimplemented(
            "GetDeployProfile: TODO(profile-store)",
        ))
    }

    /// Body of [`HostService::put_deploy_profile`]; the trait method delegates here.
    pub(crate) async fn put_deploy_profile_impl(
        &self,
        request: Request<PutDeployProfileRequest>,
    ) -> Result<Response<PutDeployProfileResponse>, Status> {
        // TODO(profile-store): implement — operator only; a refused profile answers `saved: false`
        // with the field, never an error status.
        let _ = (request, &self.deploy_profiles);
        Err(Status::unimplemented(
            "PutDeployProfile: TODO(profile-store)",
        ))
    }

    /// Body of [`HostService::delete_deploy_profile`]; the trait method delegates here.
    pub(crate) async fn delete_deploy_profile_impl(
        &self,
        request: Request<DeleteDeployProfileRequest>,
    ) -> Result<Response<DeleteDeployProfileResponse>, Status> {
        // TODO(profile-store): implement — operator only, routed by `daemon_instance_id`.
        let _ = (request, &self.deploy_profiles);
        Err(Status::unimplemented(
            "DeleteDeployProfile: TODO(profile-store)",
        ))
    }
}
