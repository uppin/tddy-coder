//! `GetHostLifecycle`, `StartHost`, `StopHost`: routed to the host's parent daemon (the first
//! segment of the host id), then served through the `HostLifecycleResolver` with the caller's
//! identity. `Unsupported` / `NotApplicable` → FAILED_PRECONDITION with the reason; `UnknownHost`
//! → NOT_FOUND; `Unreachable` → UNAVAILABLE; `Rejected` → PERMISSION_DENIED.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    GetHostLifecycleRequest, GetHostLifecycleResponse,
    HostLifecycleCapabilities as ProtoCapabilities, HostLifecycleOpRequest,
    HostLifecycleOpResponse, HostLifecycleState as ProtoState, HostPowerState,
};

use super::HostServiceImpl;
use crate::host_lifecycle::{HostLifecycleError, HostLifecycleState, HostPower};

impl HostServiceImpl {
    pub(crate) async fn get_host_lifecycle_impl(
        &self,
        request: Request<GetHostLifecycleRequest>,
    ) -> Result<Response<GetHostLifecycleResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // A host is served by its parent daemon; this daemon answers only its own.
        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self
            .rpc_served_by_peer("GetHostLifecycle", parent, &req)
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
        let state = lifecycle.state().await.map_err(lifecycle_status)?;
        Ok(Response::new(GetHostLifecycleResponse {
            state: Some(proto_state(&state)),
        }))
    }

    pub(crate) async fn start_host_impl(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self.rpc_served_by_peer("StartHost", parent, &req).await? {
            return Ok(Response::new(answered));
        }

        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        let Some(resolver) = &self.host_lifecycles else {
            return Err(Status::failed_precondition(
                "this daemon was started without host lifecycles",
            ));
        };
        let Some(registry) = &self.task_registry else {
            return Err(Status::failed_precondition(
                "this daemon was started without a task registry",
            ));
        };

        let lifecycle = resolver
            .resolve(&subject, &req.host_id)
            .await
            .map_err(lifecycle_status)?;
        let started = lifecycle
            .start(registry, &req.requested_by_session_id)
            .await
            .map_err(lifecycle_status)?;
        let state_after = lifecycle.state().await.ok();
        Ok(Response::new(HostLifecycleOpResponse {
            task_id: started.task_id.0,
            task_daemon_instance_id: started.daemon_instance_id,
            state: state_after.as_ref().map(proto_state),
        }))
    }

    pub(crate) async fn stop_host_impl(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        let parent = crate::host_lifecycle::parent_instance_of(&req.host_id);
        if let Some(answered) = self.rpc_served_by_peer("StopHost", parent, &req).await? {
            return Ok(Response::new(answered));
        }

        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        let Some(resolver) = &self.host_lifecycles else {
            return Err(Status::failed_precondition(
                "this daemon was started without host lifecycles",
            ));
        };
        let Some(registry) = &self.task_registry else {
            return Err(Status::failed_precondition(
                "this daemon was started without a task registry",
            ));
        };

        let lifecycle = resolver
            .resolve(&subject, &req.host_id)
            .await
            .map_err(lifecycle_status)?;
        let started = lifecycle
            .stop(registry, &req.requested_by_session_id)
            .await
            .map_err(lifecycle_status)?;
        let state_after = lifecycle.state().await.ok();
        Ok(Response::new(HostLifecycleOpResponse {
            task_id: started.task_id.0,
            task_daemon_instance_id: started.daemon_instance_id,
            state: state_after.as_ref().map(proto_state),
        }))
    }
}

/// A provider refusal as the RPC's status: the reason travels in the message.
pub(crate) fn lifecycle_status(error: HostLifecycleError) -> Status {
    match error {
        HostLifecycleError::Unsupported { .. } | HostLifecycleError::NotApplicable { .. } => {
            Status::failed_precondition(error.to_string())
        }
        HostLifecycleError::UnknownHost(_) => Status::not_found(error.to_string()),
        HostLifecycleError::Unreachable(_) => Status::unavailable(error.to_string()),
        HostLifecycleError::Rejected(_) => Status::permission_denied(error.to_string()),
    }
}

/// The last-observed lifecycle as the wire names it.
pub(crate) fn proto_state(state: &HostLifecycleState) -> ProtoState {
    let (power, power_detail) = match &state.power {
        HostPower::Running => (HostPowerState::HostPowerRunning, String::new()),
        HostPower::Stopped => (HostPowerState::HostPowerStopped, String::new()),
        HostPower::Starting => (HostPowerState::HostPowerStarting, String::new()),
        HostPower::Stopping => (HostPowerState::HostPowerStopping, String::new()),
        HostPower::Failed(detail) => (HostPowerState::HostPowerFailed, detail.clone()),
        HostPower::Unknown(word) => (HostPowerState::HostPowerUnknown, word.clone()),
    };
    ProtoState {
        host_id: state.host_id.clone(),
        power: power as i32,
        power_detail,
        shutdown_at_unix_ms: state.shutdown_at_unix_ms,
        capabilities: Some(ProtoCapabilities {
            start: state.capabilities.start,
            stop: state.capabilities.stop,
            set_shutdown: state.capabilities.set_shutdown,
            extend_shutdown: state.capabilities.extend_shutdown,
            cancel_shutdown: state.capabilities.cancel_shutdown,
        }),
        observed_unix_ms: state.observed_unix_ms,
    }
}
