//! The session host as the agent topic's, the split topic's and the launch topic's callbacks (see
//! [`AgentHostCallbacks`], [`SplitHost`] and [`LaunchHost`]).
//!
//! Each method forwards to the host method or impl that already does the work, so the topic and
//! every other caller take exactly one path.

mod session_room_opening;

use std::path::Path;
use std::sync::Arc;

use tddy_daemon_extensions::{OpenedRoom, RemoteSnapshotSource, WorktreeSnapshot};
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
use tddy_service_interface::proto::session::{
    DeleteSessionRequest, DeleteSessionResponse, StartSessionRequest, StartSessionResponse,
};
use tddy_session_agents::session_agent_clone::HostedClone;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_session_files_api::api::service::LocalSessionFiles;

use super::agent_host_callbacks::AgentHostCallbacks;
use super::launch_ports::LaunchHost;
use super::session_acting_identity::{SessionAccountAccess, SessionIdentity};
use super::split_ports::{SplitHost, SplitSessionAgents};
use super::DaemonSessionHost;

#[async_trait::async_trait]
impl AgentHostCallbacks for DaemonSessionHost {
    async fn worktree_snapshot(
        &self,
        session_token: &str,
        codebase_session_id: &str,
        codebase_instance_id: &str,
    ) -> Result<WorktreeSnapshot, Status> {
        RemoteSnapshotSource::snapshot(
            self,
            session_token,
            codebase_session_id,
            codebase_instance_id,
        )
        .await
    }

    async fn run_exec_tool_locally(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
        os_user: &str,
    ) -> ExecuteToolResponse {
        DaemonSessionHost::run_exec_tool_locally(self, req, sessions_base, worktree_root, os_user)
            .await
    }

    fn hosted_clone_for(&self, session_id: &str) -> Option<Arc<HostedClone>> {
        self.local_exec_tools().hosted_clone_for(session_id)
    }

    fn approval_routes(&self) -> Option<Arc<dyn tddy_coding_subagent_api::api::ApprovalRouting>> {
        self.installs.approval_routes.clone()
    }

    async fn run_hosted_clone_tool(
        &self,
        req: &ExecuteToolRequest,
        clone: &HostedClone,
    ) -> ExecuteToolResponse {
        self.local_exec_tools()
            .run_hosted_clone_tool(req, clone)
            .await
    }

    async fn ensure_session_room(
        &self,
        session_id: &str,
        session_dir: &Path,
        worktree_root: &Path,
    ) -> Result<Option<OpenedRoom>, Status> {
        DaemonSessionHost::ensure_session_room(self, session_id, session_dir, worktree_root).await
    }
}

#[async_trait::async_trait]
impl SplitHost for DaemonSessionHost {
    async fn start_workspace_session(
        &self,
        req: StartSessionRequest,
        progress: &AttachmentProgressSink,
    ) -> Result<Response<StartSessionResponse>, Status> {
        self.launch_sessions()
            .start_session_core(req, progress)
            .await
    }

    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        self.launch_sessions()
            .delete_session_at_session_coordinate(request)
            .await
    }

    fn session_files(&self) -> Arc<LocalSessionFiles> {
        Arc::new(Arc::new(self.clone()).session_files_service())
    }

    fn session_agents(&self) -> Arc<SplitSessionAgents> {
        Arc::new(self.session_agents_service())
    }
}

impl LaunchHost for DaemonSessionHost {
    fn sandbox_rpc_handler(
        &self,
        session_id: &str,
        session_dir: &Path,
    ) -> Arc<dyn tddy_sandbox_runner_api::api::HostRpcHandler> {
        DaemonSessionHost::sandbox_rpc_handler(self, session_id, session_dir)
    }

    fn work_queue(
        &self,
    ) -> Result<Arc<dyn tddy_work_queue_api::api::rpc::WorkQueueHandler>, Status> {
        Ok(self.rpc_families()?.work_queue_handler())
    }

    fn session_account_access(&self, session_token: &str) -> SessionAccountAccess {
        DaemonSessionHost::session_account_access(self, session_token)
    }

    fn subject_account_access(&self, subject: &str) -> SessionAccountAccess {
        DaemonSessionHost::subject_account_access(self, subject)
    }

    fn pull_requests(
        &self,
    ) -> Arc<dyn tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests> {
        Arc::new(self.clone())
    }

    fn session_identity(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
        session_token: &str,
    ) -> SessionIdentity {
        DaemonSessionHost::session_identity(self, os_user, session_id, project_id, session_token)
    }

    fn orchestrator_running(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        session_token: &str,
    ) {
        self.subscribe_orchestrator_to_trunk(os_user, project_id, session_id, session_token);
    }
}
