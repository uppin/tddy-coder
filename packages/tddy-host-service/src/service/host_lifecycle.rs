//! `GetHostLifecycle`, `StartHost`, `StopHost`: routed to the host's parent daemon (the first
//! segment of the host id), then served through the `HostLifecycleResolver` with the caller's
//! identity. `Unsupported` / `NotApplicable` → FAILED_PRECONDITION with the reason; `UnknownHost`
//! → NOT_FOUND; `Unreachable` → UNAVAILABLE; `Rejected` → PERMISSION_DENIED.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::host::{
    GetHostLifecycleRequest, GetHostLifecycleResponse, HostLifecycleOpRequest,
    HostLifecycleOpResponse,
};

use super::HostServiceImpl;

impl HostServiceImpl {
    pub(crate) async fn get_host_lifecycle_impl(
        &self,
        request: Request<GetHostLifecycleRequest>,
    ) -> Result<Response<GetHostLifecycleResponse>, Status> {
        let _ = (request, &self.host_lifecycles, &self.task_registry);
        // TODO(coder-lifecycle): implement
        Err(Status::unimplemented("GetHostLifecycle"))
    }

    pub(crate) async fn start_host_impl(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        let _ = request;
        // TODO(coder-lifecycle): implement
        Err(Status::unimplemented("StartHost"))
    }

    pub(crate) async fn stop_host_impl(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        let _ = request;
        // TODO(coder-lifecycle): implement
        Err(Status::unimplemented("StopHost"))
    }
}
