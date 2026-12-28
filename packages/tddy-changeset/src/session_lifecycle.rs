//! The unified session directory's lifecycle: the creators that materialize it through the
//! filesystem port and the bootstrap they serve. The pure path layout
//! ([`unified_session_dir_path`], the session-id segment rule) lives in the format library
//! (`tddy_changeset_format::session_lifecycle`) and is re-exported here, where the module has
//! always lived.
//!
//! PRD: one UUID v7 per process, one `sessions/<id>/` tree.

pub use tddy_changeset_format::session_lifecycle::{
    resolve_effective_session_id, unified_session_dir_path, validate_session_id_segment,
    SessionIdValidationError,
};

use std::path::{Path, PathBuf};

use crate::error::WorkflowError;
use crate::session_dir::{create_session_dir_with_id_on, SESSIONS_SUBDIR};

/// Create or ensure the unified session directory: `{session_base}/sessions/{session_id}/`.
pub fn materialize_unified_session_directory(
    fs: &dyn tddy_fs_contract::Fs,
    session_base: &Path,
    session_id: &str,
) -> Result<PathBuf, WorkflowError> {
    log::debug!(
        "materialize_unified_session_directory: session_base={:?} session_id={}",
        session_base,
        session_id
    );
    create_session_dir_with_id_on(fs, session_base, session_id)
}

/// Trait for injecting a single bootstrap path (hooks, presenter, spawners).
pub trait SessionLifecycleBootstrap: Send + Sync {
    fn ensure_session_directory(
        &self,
        session_base: &Path,
        session_id: &str,
    ) -> Result<PathBuf, WorkflowError>;
}

/// Production default: unified `sessions/<id>/` tree via [`materialize_unified_session_directory`].
pub struct UnifiedSessionTreeBootstrap {
    /// The filesystem the session directory is created on.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionLifecycleBootstrap for UnifiedSessionTreeBootstrap {
    fn ensure_session_directory(
        &self,
        session_base: &Path,
        session_id: &str,
    ) -> Result<PathBuf, WorkflowError> {
        log::debug!(
            "UnifiedSessionTreeBootstrap::ensure_session_directory base={:?} id={}",
            session_base,
            session_id
        );
        materialize_unified_session_directory(&*self.fs, session_base, session_id)
    }
}

#[cfg(test)]
#[path = "session_lifecycle_tests.rs"]
mod tests;
