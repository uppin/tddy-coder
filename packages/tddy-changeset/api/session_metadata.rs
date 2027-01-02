//! The `.session.yaml` record's reads and writes, every one through the filesystem port and
//! reporting the store interface's [`WorkflowError`]. The record itself and its pure accessors
//! live in the format library (`tddy_changeset_format::session_metadata`); `tddy-changeset`
//! re-exports both at `session_metadata`'s old path.

use std::path::{Path, PathBuf};

use tddy_session_store_api::api::error::WorkflowError;

pub use tddy_changeset_format::session_metadata::{
    is_orchestrator_role, paired_agent, InitialToolSessionMetadataOpts, SessionMetadata,
    SESSION_METADATA_FILENAME,
};

/// Writes `.session.yaml` for a newly created session directory.
///
/// `session_id` is taken from `session_dir`'s final path segment so it stays aligned with the
/// on-disk layout (`…/sessions/<id>/`).
pub fn write_initial_tool_session_metadata_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    opts: InitialToolSessionMetadataOpts,
) -> Result<(), WorkflowError> {
    let session_id = session_dir
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            WorkflowError::WriteFailed(
                "write_initial_tool_session_metadata: session_dir has no usable basename"
                    .to_string(),
            )
        })?
        .to_string();
    let metadata = SessionMetadata::initial_tool(session_id, opts);
    write_session_metadata_on(fs, session_dir, &metadata)
}

/// Write session metadata to the session directory.
///
/// Goes through the port's atomic write: a session whose `.session.yaml` is
/// truncated is a session the daemon and the web can no longer see, even while its agent process
/// is alive, so a failed rewrite must leave the previous file standing rather than empty it.
pub fn write_session_metadata_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    metadata: &SessionMetadata,
) -> Result<(), WorkflowError> {
    let path = session_dir.join(SESSION_METADATA_FILENAME);
    let contents =
        serde_yaml::to_string(metadata).map_err(|e| WorkflowError::WriteFailed(e.to_string()))?;
    fs.write_atomic(&path, contents.as_bytes(), None)
        .map_err(|e| WorkflowError::WriteFailed(e.to_string()))
}

/// Atomically update the `activity_status` field in an existing `.session.yaml`.
///
/// Reads the metadata, sets `activity_status = Some(status.to_string())`, bumps `updated_at`,
/// and writes it back. All other fields are preserved.
///
/// Used by the `ReportSessionStatus` gRPC handler to record the latest hook-reported status.
pub fn update_activity_status_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    status: &str,
) -> Result<(), WorkflowError> {
    let mut metadata = read_session_metadata_on(fs, session_dir)?;
    metadata.activity_status = Some(status.to_string());
    metadata.updated_at = chrono::Utc::now().to_rfc3339();
    write_session_metadata_on(fs, session_dir, &metadata)
}

/// Set `pending_elicitation` in an existing `.session.yaml`, and say whether the session waits on a
/// question.
///
/// Writes only when the flag changes: a status report that leaves it alone — nearly all of them —
/// does not rewrite the file. Used by the `ReportSessionStatus` handler alongside the pending
/// question it records or clears (`#home-inbox` 3/8).
pub fn set_pending_elicitation_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    pending: bool,
) -> Result<(), WorkflowError> {
    let mut metadata = read_session_metadata_on(fs, session_dir)?;
    if metadata.pending_elicitation == pending {
        return Ok(());
    }
    metadata.pending_elicitation = pending;
    metadata.updated_at = chrono::Utc::now().to_rfc3339();
    write_session_metadata_on(fs, session_dir, &metadata)
}

/// Read session metadata from the session directory.
pub fn read_session_metadata_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<SessionMetadata, WorkflowError> {
    let path = session_dir.join(SESSION_METADATA_FILENAME);
    let contents = fs
        .read_to_string(&path)
        .map_err(|e| WorkflowError::WriteFailed(e.to_string()))?;
    serde_yaml::from_str(&contents).map_err(|e| WorkflowError::WriteFailed(e.to_string()))
}

/// The repo root of the session at `session_dir`: the `changeset.yaml` manifest's `repo_path`,
/// else the `.session.yaml` record's — whichever names it.
pub fn repo_root_for_session(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Option<PathBuf> {
    super::store::read_changeset_on(fs, session_dir)
        .ok()
        .and_then(|changeset| changeset.repo_path)
        .or_else(|| read_session_metadata_on(fs, session_dir).ok()?.repo_path)
        .map(PathBuf::from)
}
