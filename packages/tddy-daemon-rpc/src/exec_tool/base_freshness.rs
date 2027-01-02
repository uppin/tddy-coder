//! `CheckBaseFreshness` and `RefreshHome` answered on this host (`#orchestra` 4/9).
//!
//! Routed from `run_locally` ahead of the local runner, as the session message tools are. Served to
//! an orchestrator role alone, on **the caller's own home worktree** — the checkout its session
//! record names — against its project's trunk ref
//! ([`tddy_projects::project_storage::effective_integration_base_ref_for_project`]). A worker
//! session is refused.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_git_contract::BaseFreshness;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_tool_engine_session_tools::base_freshness_tools::{
    execute_base_freshness_tool, BaseFreshnessPort,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

use super::project_home::caller::{orchestrator_caller, record_call};
use super::ExecToolRpcHandler;

/// [`BaseFreshnessPort`] over this host: the caller's home worktree and its project's trunk.
struct DaemonBaseFreshness {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    git: tddy_git_exec_contract::GitResolver,
    host_git: std::sync::Arc<dyn tddy_git_api::api::HostGit>,
    sessions_base: PathBuf,
    projects_dir: PathBuf,
}

impl DaemonBaseFreshness {
    /// The caller's home worktree and the trunk ref of its project.
    fn home_and_trunk(&self, caller: &HomeCaller) -> Result<(PathBuf, String), String> {
        let dir = unified_session_dir_path(&self.sessions_base, &caller.session_id);
        let home = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &dir,
        )
        .map_err(|e| format!("session {}'s record cannot be read: {e}", caller.session_id))?
        .repo_path
        .ok_or_else(|| format!("session {} has no home worktree", caller.session_id))?;
        let trunk = tddy_projects::project_storage::effective_integration_base_ref_for_project(
            &(self.git)().map_err(|e| e.to_string())?,
            &*self.host_git,
            self.fs.as_ref(),
            &self.projects_dir,
            &caller.project_id,
        )
        .map_err(|e| format!("the project's trunk could not be resolved: {e}"))?;
        Ok((PathBuf::from(home), trunk))
    }
}

#[async_trait]
impl BaseFreshnessPort for DaemonBaseFreshness {
    async fn check_base_freshness(&self, caller: &HomeCaller) -> Result<BaseFreshness, String> {
        let (home, trunk) = self.home_and_trunk(caller)?;
        let git = std::sync::Arc::clone(&self.git);
        let plumbing = std::sync::Arc::clone(&self.host_git);
        tokio::task::spawn_blocking(move || {
            plumbing.base_freshness(&git().map_err(|e| e.to_string())?, &home, &trunk)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn refresh_home(&self, caller: &HomeCaller) -> Result<BaseFreshness, String> {
        let (home, trunk) = self.home_and_trunk(caller)?;
        let git = (self.git)().map_err(|e| e.to_string())?;
        let plumbing = std::sync::Arc::clone(&self.host_git);
        tokio::task::spawn_blocking(move || plumbing.refresh_home(&git, &home, &trunk))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|refusal| refusal.to_string())
    }
}

impl ExecToolRpcHandler {
    /// Serve `req`'s base-freshness tool for an orchestrator caller and record the call.
    pub(super) async fn run_base_freshness_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let caller = orchestrator_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        let os_user = self.os_user_of(&req.session_token)?;
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(&os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let port = DaemonBaseFreshness {
            fs: std::sync::Arc::clone(&self.fs),
            git: std::sync::Arc::clone(&self.git),
            host_git: crate::installed_host_git(&self.host_git)?,
            sessions_base: sessions_base.to_path_buf(),
            projects_dir,
        };
        let outcome = execute_base_freshness_tool(&port, &caller, &req.tool_name).await;
        let response = ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        };
        record_call(&self.fs, sessions_base, req, &response);
        Ok(response)
    }
}
