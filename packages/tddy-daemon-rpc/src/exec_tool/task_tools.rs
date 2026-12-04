//! The daemon's task tools: `TaskToolPort` over the shared `TaskRegistry`, scoped to what a caller
//! may follow — its own tasks, its children's (sessions whose changeset names it as their
//! `orchestrator_session_id`, and sessions bound to its work items), and the start/stop tasks of
//! hosts on its roster. A call naming another daemon is forwarded to it.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_rpc::Status;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_task::{TaskHandle, TaskRegistry};
use tddy_tool_engine::task_tools::{
    TaskGrepArgs, TaskListArgs, TaskReadArgs, TaskToolPort, TaskWaitArgs,
};
use tddy_tool_engine::ToolOutcome;
use tddy_worktree_service::session_target::HomeCaller;

/// Whether a caller may follow a task.
#[async_trait]
pub trait TaskScope: Send + Sync {
    async fn visible(&self, home: &HomeCaller, task: &TaskHandle) -> bool;
}

/// The host ids on a session's roster (`tddy-host-roster`'s entries, in the daemon).
#[async_trait]
pub trait RosterHostIds: Send + Sync {
    async fn host_ids(&self, session_id: &str) -> Vec<String>;
}

/// The scope over a sessions dir and the caller's roster.
pub struct SessionTaskScope {
    sessions_base: PathBuf,
    roster: Arc<dyn RosterHostIds>,
}

impl SessionTaskScope {
    pub fn new(sessions_base: PathBuf, roster: Arc<dyn RosterHostIds>) -> Self {
        Self {
            sessions_base,
            roster,
        }
    }
}

#[async_trait]
impl TaskScope for SessionTaskScope {
    async fn visible(&self, home: &HomeCaller, task: &TaskHandle) -> bool {
        let _ = (home, task, &self.sessions_base, &self.roster);
        todo!("TODO(task-tools): implement")
    }
}

/// Forwards a task tool call to the daemon holding the task.
#[async_trait]
pub trait TaskToolPeers: Send + Sync {
    async fn forward(
        &self,
        daemon_instance_id: &str,
        home: &HomeCaller,
        tool_name: &str,
        args_json: &str,
    ) -> ToolOutcome;
}

/// The task tools of this daemon.
pub struct DaemonTaskTools {
    registry: TaskRegistry,
    scope: Arc<dyn TaskScope>,
    local_instance_id: String,
    peers: Option<Arc<dyn TaskToolPeers>>,
}

impl DaemonTaskTools {
    pub fn new(
        registry: TaskRegistry,
        scope: Arc<dyn TaskScope>,
        local_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            registry,
            scope,
            local_instance_id: local_instance_id.into(),
            peers: None,
        }
    }

    /// Forward calls naming another daemon through `peers`.
    #[must_use]
    pub fn with_peers(mut self, peers: Arc<dyn TaskToolPeers>) -> Self {
        self.peers = Some(peers);
        self
    }

    /// Run `tool_name` for `home`: forwarded when `args_json` names another daemon, served here otherwise.
    pub async fn run(&self, home: &HomeCaller, tool_name: &str, args_json: &str) -> ToolOutcome {
        let _ = (
            home,
            tool_name,
            args_json,
            &self.local_instance_id,
            &self.peers,
        );
        todo!("TODO(task-tools): implement")
    }
}

#[async_trait]
impl TaskToolPort for DaemonTaskTools {
    async fn list_tasks(&self, home: &HomeCaller, args: TaskListArgs) -> Result<Value, String> {
        let _ = (home, args, &self.registry, &self.scope);
        todo!("TODO(task-tools): implement")
    }

    async fn read_task_output(
        &self,
        home: &HomeCaller,
        args: TaskReadArgs,
    ) -> Result<Value, String> {
        let _ = (home, args);
        todo!("TODO(task-tools): implement")
    }

    async fn wait_for_task(&self, home: &HomeCaller, args: TaskWaitArgs) -> Result<Value, String> {
        let _ = (home, args);
        todo!("TODO(task-tools): implement")
    }

    async fn cancel_task(
        &self,
        home: &HomeCaller,
        task_id: String,
        daemon_instance_id: Option<String>,
    ) -> Result<Value, String> {
        let _ = (home, task_id, daemon_instance_id);
        todo!("TODO(task-tools): implement")
    }

    async fn grep_task_output(
        &self,
        home: &HomeCaller,
        args: TaskGrepArgs,
    ) -> Result<Value, String> {
        let _ = (home, args);
        todo!("TODO(task-tools): implement")
    }
}

impl super::ExecToolRpcHandler {
    /// Serve `req`'s task tool for its project-home caller through the attached `DaemonTaskTools`.
    pub(super) async fn run_task_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &std::path::Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let _ = (req, sessions_base, self.project_home_host.task_tools.get());
        // TODO(task-tools): implement
        Err(Status::unimplemented("task tools"))
    }
}
