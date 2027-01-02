//! The gate a session-file attach passes before its bytes are read: the named session must be a
//! session of the queue's project on this host — the same trust level the repository arm has — and
//! the only session roots a work item file may read are uploads and artifacts (the scope the agent
//! tool parses to, and the one the RPC refuses every other `HostDocumentScope` down to).
//!
//! One helper for both callers — the `AttachWorkItemFile` RPC and the agent's
//! `work_item_attach_file` — so the two cannot drift apart on which session lends what.

use std::path::{Path, PathBuf};

use tddy_service_interface::proto::types::HostDocumentScope;
use tddy_tool_engine_session_tools::work_queue_tools::SessionFileScope;

/// The host-document scope and session id a session-file ref resolves under, after the gate.
///
/// `Err` is always a permission refusal — the named session is not a session of the queue's
/// project on this host, or cannot be looked at — which the RPC answers `PERMISSION_DENIED` and
/// the agent tool answers with its text.
///
/// `named_session_id` empty or absent is the queue owner's own session — the same reading the
/// proto arm and the agent tool give an empty `session_id`. The gate reads the session's
/// `.session.yaml` under `sessions_base`, the one the host-document resolver itself derives
/// (`sessions_base_for_user`), so the gate and the read can never disagree about which directory
/// tree the session lives in. `None` is a user with no sessions directory, which is refused.
pub(crate) fn session_file_read_of(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: Option<&Path>,
    queue_project_id: &str,
    queue_owner_session_id: &str,
    named_session_id: Option<&str>,
    scope: SessionFileScope,
) -> Result<(HostDocumentScope, String), String> {
    let session_id = named_session_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .unwrap_or(queue_owner_session_id);
    let sessions_base =
        sessions_base.ok_or_else(|| "could not resolve the sessions path".to_string())?;
    let session_dir: PathBuf = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
        sessions_base,
        session_id,
    );
    let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
        fs.as_ref(),
        &session_dir,
    )
    .map_err(|error| {
        format!("session '{session_id}' is not a session of this project on this host ({error})")
    })?;
    if metadata.project_id != queue_project_id {
        return Err(format!(
            "session '{session_id}' does not belong to the queue's project"
        ));
    }
    let scope = match scope {
        SessionFileScope::Upload => HostDocumentScope::SessionUpload,
        SessionFileScope::Artifact => HostDocumentScope::SessionArtifact,
    };
    Ok((scope, session_id.to_string()))
}

/// The session-file scope a `WorkQueueSessionFileRef.scope` names, or `None` for any scope that
/// names no session root a work item file may read (e.g. `SESSION_WORKTREE`).
pub(crate) fn scope_of_host_document(scope: HostDocumentScope) -> Option<SessionFileScope> {
    match scope {
        HostDocumentScope::SessionUpload => Some(SessionFileScope::Upload),
        HostDocumentScope::SessionArtifact => Some(SessionFileScope::Artifact),
        _ => None,
    }
}
