//! `WriteSessionFile` and `ListSessionFiles` answered on this host (`#orchestra` 3/9).
//!
//! Served to orchestrator roles alone, routed from `run_locally` ahead of the local runner as the
//! message tools are. The write goes into the calling session's own directory, resolved from the
//! session the exec-tool path authenticated, and nowhere else.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_files_api::api::session_files::{SessionFile, SessionFileStores};
use tddy_tool_engine_session_tools::session_file_tools::{
    execute_session_file_tool, SessionFileEntry, SessionFilePort, WriteSessionFileArgs,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

use super::project_home::caller::orchestrator_caller;
use super::ExecToolRpcHandler;

/// [`SessionFilePort`] over one session directory of this host.
struct DaemonSessionFiles {
    stores: Arc<dyn SessionFileStores>,
    sessions_base: PathBuf,
    daemon_instance_id: String,
}

impl DaemonSessionFiles {
    fn session_dir_of(&self, caller: &HomeCaller) -> PathBuf {
        tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            &caller.session_id,
        )
    }
}

fn entry_of(file: SessionFile) -> SessionFileEntry {
    SessionFileEntry {
        name: file.name,
        size_bytes: file.size_bytes,
        modified_unix_ms: file.modified_unix_ms,
    }
}

#[async_trait]
impl SessionFilePort for DaemonSessionFiles {
    async fn write_session_file(
        &self,
        caller: &HomeCaller,
        args: WriteSessionFileArgs,
    ) -> Result<SessionFileEntry, String> {
        self.stores
            .write(&self.session_dir_of(caller), &args.name, &args.content)
            .map(entry_of)
            .map_err(|e| e.to_string())
    }

    async fn list_session_files(
        &self,
        caller: &HomeCaller,
    ) -> Result<Vec<SessionFileEntry>, String> {
        self.stores
            .list(&self.session_dir_of(caller))
            .map(|files| files.into_iter().map(entry_of).collect())
            .map_err(|e| format!("session files could not be listed: {e}"))
    }

    fn holding_daemon(&self) -> String {
        self.daemon_instance_id.clone()
    }
}

impl ExecToolRpcHandler {
    /// Serve `req`'s session-file tool for its caller, an orchestrator session of `sessions_base`.
    pub(super) async fn run_session_file_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let caller = orchestrator_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        let port = DaemonSessionFiles {
            stores: Arc::clone(&self.session_file_stores),
            sessions_base: sessions_base.to_path_buf(),
            daemon_instance_id: local_instance_id_for_config(&self.config),
        };
        let outcome =
            execute_session_file_tool(&port, &caller, &req.tool_name, &req.args_json).await;
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }
}
