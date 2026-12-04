//! The daemon's host tools: `HostToolPort` over this daemon's hosts rosters (`tddy-host-roster`)
//! and the host lifecycle resolver (routed to each host's parent through `HostService` in the
//! daemon wiring). Every operation names a host on the caller's own roster, or is refused.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_host_roster::HostRoster;
use tddy_host_service::host_lifecycle::HostLifecycleResolver;
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_rpc::Status;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_task::TaskRegistry;
use tddy_tool_engine::host_tools::{HostToolPort, ScheduleShutdown};
use tddy_worktree_service::session_target::HomeCaller;

/// The host tools of this daemon, for one caller.
pub struct DaemonHostTools {
    roster: Arc<HostRoster>,
    lifecycles: Arc<dyn HostLifecycleResolver>,
    tasks: TaskRegistry,
    caller: RosterCaller,
}

impl DaemonHostTools {
    pub fn new(
        roster: Arc<HostRoster>,
        lifecycles: Arc<dyn HostLifecycleResolver>,
        tasks: TaskRegistry,
        caller: RosterCaller,
    ) -> Self {
        Self {
            roster,
            lifecycles,
            tasks,
            caller,
        }
    }
}

#[async_trait]
impl HostToolPort for DaemonHostTools {
    async fn list_hosts(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = (home, &self.roster, &self.caller);
        todo!("TODO(host-tools): implement")
    }

    async fn add_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        todo!("TODO(host-tools): implement")
    }

    async fn remove_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        todo!("TODO(host-tools): implement")
    }

    async fn start_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id, &self.lifecycles, &self.tasks);
        todo!("TODO(host-tools): implement")
    }

    async fn stop_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        todo!("TODO(host-tools): implement")
    }

    async fn schedule_host_shutdown(
        &self,
        home: &HomeCaller,
        host_id: &str,
        change: ScheduleShutdown,
    ) -> Result<Value, String> {
        let _ = (home, host_id, change);
        todo!("TODO(host-tools): implement")
    }
}

impl super::ExecToolRpcHandler {
    /// Serve `req`'s host tool for its project-home caller over the attached roster and lifecycles.
    pub(super) async fn run_host_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &std::path::Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let _ = (req, sessions_base);
        // TODO(host-tools): implement
        Err(Status::unimplemented("host tools"))
    }
}
