//! Where a headless conversation keeps its files, and what removes them.

use std::io;
use std::path::{Path, PathBuf};

/// The files headless coding-agent conversations leave on a host.
pub trait HeadlessConversationFiles: Send + Sync {
    /// The directory under `tddy_data_dir` that holds one subdirectory per conversation, named by
    /// the conversation's id.
    fn conversations_dir(&self, tddy_data_dir: &Path) -> PathBuf;

    /// Create `dir` for a conversation of the daemon `daemon_instance_id`, tagged with that daemon,
    /// before anything else is written into it.
    fn claim(&self, dir: &Path, daemon_instance_id: &str) -> io::Result<()>;

    /// Record `files`, written outside `dir` for its conversation, so the close and the start-up
    /// sweep remove them too.
    fn record_written(&self, dir: &Path, files: &[PathBuf]) -> io::Result<()>;

    /// Remove what conversation `conversation_id` under `tddy_data_dir` left: the recorded files,
    /// then its directory. Returns the recorded files removed.
    fn close(&self, tddy_data_dir: &Path, conversation_id: &str) -> io::Result<Vec<PathBuf>>;

    /// Remove what every conversation of the daemon `daemon_instance_id` left under
    /// `tddy_data_dir`. Returns the conversations whose files were removed.
    fn sweep(&self, tddy_data_dir: &Path, daemon_instance_id: &str) -> io::Result<Vec<String>>;
}
