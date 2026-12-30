//! The log sink's interface: pointing the process's log output into a session directory.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_fs_contract::Fs;

/// The two operations that point the process's log output into a session directory.
pub trait SessionLogs: Send + Sync {
    /// Send the default logger's output to the file at `path`, written through `fs`.
    fn redirect_debug_output(&self, fs: Arc<dyn Fs>, path: &Path);

    /// Redirect the log output into `session_dir` unless the run already chose an output, and
    /// answer where the conversation is written.
    fn resolve_log_defaults(
        &self,
        fs: Arc<dyn Fs>,
        conversation_output_path: Option<PathBuf>,
        debug_output_path: Option<&Path>,
        session_dir: &Path,
    ) -> Option<PathBuf>;
}
