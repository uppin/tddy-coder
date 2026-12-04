//! Where kept tasks live on disk: `<root>/<task_id>/task.json` (kind, session, labels, created,
//! status, finished) and `<root>/<task_id>/log.jsonl` (the line log), through the `tddy-fs` port.
//!
//! A kept task is restored by the next registry on the same root as a finished task; one that was
//! still running when its registry stopped reads `Failed { DAEMON_RESTARTED }`. Entries older than
//! [`KEPT_TASK_TTL`] are dropped at restore.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How long a kept task is kept after it finished.
pub const KEPT_TASK_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// The failure message of a task that was running when its registry stopped.
pub const DAEMON_RESTARTED: &str = "daemon restarted";

/// The on-disk home of kept tasks.
#[derive(Debug, Clone)]
pub struct TaskStore {
    fs: Arc<dyn tddy_fs::Fs>,
    root: PathBuf,
}

impl TaskStore {
    pub fn new(fs: Arc<dyn tddy_fs::Fs>, root: PathBuf) -> Self {
        Self { fs, root }
    }

    /// The root directory kept tasks are written under.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file-system port the store writes through.
    pub fn fs(&self) -> Arc<dyn tddy_fs::Fs> {
        Arc::clone(&self.fs)
    }
}
