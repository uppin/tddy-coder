//! Creating a session directory under a tddy data directory: the unified layout
//! `{base}/sessions/{id}/`, through the filesystem port.
//!
//! The layout constants are the session store's interface
//! ([`tddy_session_store_api::api::output`]); these are the creators the CLI, the daemon and the
//! RPC layer share, moved here from `tddy-session-store` so the crates that need only a directory
//! do not take the whole storage crate.

use std::path::PathBuf;

use tddy_fs_contract::Fs;
use tddy_session_store_api::api::error::WorkflowError;
pub use tddy_session_store_api::api::output::SESSIONS_SUBDIR;

/// Create a session directory at `{base}/sessions/{uuid-v7}/` and return its path.
///
/// `fs` is the filesystem port it goes through.
pub fn create_session_dir_in_on(
    fs: &dyn Fs,
    base: &std::path::Path,
) -> Result<PathBuf, WorkflowError> {
    use uuid::Uuid;
    let id = Uuid::now_v7();
    create_session_dir_with_id_on(fs, base, &id.to_string())
}

/// Create a session directory at `{base}/sessions/{id}/`.
///
/// Historically some call sites treated `base` as “already the sessions folder”; the unified
/// contract (CLI, daemon, RPC) is always `{base}/sessions/<session_id>/`, same as
/// [`create_session_dir_with_id_on`].
pub fn create_session_dir_under_on(
    fs: &dyn Fs,
    base: &std::path::Path,
    session_id: &str,
) -> Result<PathBuf, WorkflowError> {
    create_session_dir_with_id_on(fs, base, session_id)
}

/// Create a session directory at `{base}/sessions/{id}/` using the given session id.
///
/// `fs` is the filesystem port it goes through.
pub fn create_session_dir_with_id_on(
    fs: &dyn Fs,
    base: &std::path::Path,
    session_id: &str,
) -> Result<PathBuf, WorkflowError> {
    let sessions_dir = base.join(SESSIONS_SUBDIR);
    let session_dir = sessions_dir.join(session_id);
    fs.create_dir_all(&session_dir)
        .map_err(|e| WorkflowError::WriteFailed(e.to_string()))?;
    Ok(session_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_session_dir_in_uses_explicit_base_not_repo_path() {
        let sessions_home =
            std::env::temp_dir().join(format!("tddy-core-sessions-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sessions_home);
        let repo =
            std::env::temp_dir().join(format!("tddy-plan-artifact-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let got = create_session_dir_in_on(&tddy_fs_testing::DiskFs, &sessions_home).unwrap();
        assert!(
            !got.starts_with(&repo),
            "session dir must not be derived from repo path"
        );
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&sessions_home);
    }
}
