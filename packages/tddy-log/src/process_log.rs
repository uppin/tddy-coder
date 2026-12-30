//! The process's log sink behind the interface's [`SessionLogs`] port.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_fs_contract::Fs;

use crate::api::SessionLogs;
use crate::log_backend::{redirect_debug_output, resolve_log_defaults};

/// This process's logger.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessLog;

impl SessionLogs for ProcessLog {
    fn redirect_debug_output(&self, fs: Arc<dyn Fs>, path: &Path) {
        redirect_debug_output(fs, path);
    }

    fn resolve_log_defaults(
        &self,
        fs: Arc<dyn Fs>,
        conversation_output_path: Option<PathBuf>,
        debug_output_path: Option<&Path>,
        session_dir: &Path,
    ) -> Option<PathBuf> {
        resolve_log_defaults(fs, conversation_output_path, debug_output_path, session_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_log_resolves_the_conversation_path_as_the_function_does() {
        // Given a run that chose its own debug output, so nothing is redirected
        let session_dir = tempfile::tempdir().expect("temp dir");
        let debug_output = session_dir.path().join("debug.log");

        // When
        let through_the_port = ProcessLog.resolve_log_defaults(
            tddy_fs_testing::disk_fs(),
            None,
            Some(&debug_output),
            session_dir.path(),
        );
        let through_the_function = resolve_log_defaults(
            tddy_fs_testing::disk_fs(),
            None,
            Some(&debug_output),
            session_dir.path(),
        );

        // Then
        assert_eq!(through_the_port, through_the_function);
    }
}
