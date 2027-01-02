use std::sync::Arc;
use tddy_cli_sessions_api::api::SessionTerminal;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;

/// Where a split session's codebase half lives: the other daemon, and its session there.
pub(crate) struct CodebasePairing<'a> {
    pub daemon_instance_id: &'a str,
    pub session_id: &'a str,
}

pub(crate) fn write_split_agent_metadata(
    fs: &dyn tddy_fs_contract::Fs,
    session_id: &str,
    codebase: CodebasePairing<'_>,
    req: &StartSessionRequest,
    session_dir: std::path::PathBuf,
    hook_token: String,
    handle: &Arc<dyn SessionTerminal>,
) -> Result<(), Status> {
    let meta = tddy_core::SessionMetadata {
        // No repository on this host — the pairing below is how the worktree is found.
        repo_path: None,
        pid: Some(handle.pid()),
        model: Some(req.model.trim().to_string()),
        hook_token: Some(hook_token),
        codebase_daemon_instance_id: Some(codebase.daemon_instance_id.to_string()),
        codebase_session_id: Some(codebase.session_id.to_string()),
        managed_codebase: req.managed_codebase,
        ..crate::service_util::starting_session_metadata(
            session_id,
            req.project_id.trim(),
            "claude-cli",
        )
    };
    tddy_core::write_session_metadata_on(fs, &session_dir, &meta)
        .map_err(|e| Status::internal(format!("failed to write session metadata: {e}")))?;
    Ok(())
}
