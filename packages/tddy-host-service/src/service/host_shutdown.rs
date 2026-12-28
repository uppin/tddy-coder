//! `SetHostShutdown`, `ExtendHostShutdown`, `CancelHostShutdown`: routed to the host's parent daemon
//! like the other lifecycle RPCs, served through the resolver with the caller's identity, answering
//! the state after the change. Refusals map as `GetHostLifecycle`'s do.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    CancelHostShutdownRequest, ExtendHostShutdownRequest, HostShutdownResponse,
    SetHostShutdownRequest,
};

use super::host_lifecycle::{lifecycle_status, proto_state};
use super::HostServiceImpl;

impl HostServiceImpl {
    pub(crate) async fn set_host_shutdown_impl(
        &self,
        request: Request<SetHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // A host is served by its parent daemon; this daemon answers only its own.
        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self
            .rpc_served_by_peer("SetHostShutdown", parent, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        let Some(resolver) = &self.host_lifecycles else {
            return Err(Status::failed_precondition(
                "this daemon was started without host lifecycles",
            ));
        };

        let lifecycle = resolver
            .resolve(&subject, &req.host_id)
            .await
            .map_err(lifecycle_status)?;
        let state = lifecycle
            .set_shutdown(req.at_unix_ms)
            .await
            .map_err(lifecycle_status)?;
        Ok(Response::new(HostShutdownResponse {
            state: Some(proto_state(&state)),
        }))
    }

    pub(crate) async fn extend_host_shutdown_impl(
        &self,
        request: Request<ExtendHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self
            .rpc_served_by_peer("ExtendHostShutdown", parent, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        let Some(resolver) = &self.host_lifecycles else {
            return Err(Status::failed_precondition(
                "this daemon was started without host lifecycles",
            ));
        };

        let lifecycle = resolver
            .resolve(&subject, &req.host_id)
            .await
            .map_err(lifecycle_status)?;
        let state = lifecycle
            .extend_shutdown(req.by_ms)
            .await
            .map_err(lifecycle_status)?;
        Ok(Response::new(HostShutdownResponse {
            state: Some(proto_state(&state)),
        }))
    }

    pub(crate) async fn cancel_host_shutdown_impl(
        &self,
        request: Request<CancelHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self
            .rpc_served_by_peer("CancelHostShutdown", parent, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        let Some(resolver) = &self.host_lifecycles else {
            return Err(Status::failed_precondition(
                "this daemon was started without host lifecycles",
            ));
        };

        let lifecycle = resolver
            .resolve(&subject, &req.host_id)
            .await
            .map_err(lifecycle_status)?;
        let state = lifecycle
            .cancel_shutdown()
            .await
            .map_err(lifecycle_status)?;
        Ok(Response::new(HostShutdownResponse {
            state: Some(proto_state(&state)),
        }))
    }
}
