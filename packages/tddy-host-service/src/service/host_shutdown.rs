//! `SetHostShutdown`, `ExtendHostShutdown`, `CancelHostShutdown`: routed to the host's parent daemon
//! like the other lifecycle RPCs, served through the resolver, answering the state after the change.
//! Refusals map as `GetHostLifecycle`'s do.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::host::{
    CancelHostShutdownRequest, ExtendHostShutdownRequest, HostShutdownResponse,
    SetHostShutdownRequest,
};

use super::HostServiceImpl;

impl HostServiceImpl {
    pub(crate) async fn set_host_shutdown_impl(
        &self,
        request: Request<SetHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        let _ = request;
        // TODO(coder-schedule): implement
        Err(Status::unimplemented("SetHostShutdown"))
    }

    pub(crate) async fn extend_host_shutdown_impl(
        &self,
        request: Request<ExtendHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        let _ = request;
        // TODO(coder-schedule): implement
        Err(Status::unimplemented("ExtendHostShutdown"))
    }

    pub(crate) async fn cancel_host_shutdown_impl(
        &self,
        request: Request<CancelHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        let _ = request;
        // TODO(coder-schedule): implement
        Err(Status::unimplemented("CancelHostShutdown"))
    }
}
