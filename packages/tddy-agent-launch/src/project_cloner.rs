//! Port for cloning a project repository during a session start's `STEP_CLONE`.
//!
//! Production leaves the host's slot `None`, which settles SSH keys and runs
//! [`crate::clone_backend::CloneBackend`]. A test installs a double to hold a clone until
//! cancelled or to provision from a local repository without an SSH transport.

use std::collections::BTreeMap;
use std::path::Path;

/// Clones `git_url` into `dest` during a session start's `STEP_CLONE`.
pub trait ProjectCloner: Send + Sync {
    fn clone_repo(
        &self,
        git_url: &str,
        dest: &Path,
        env: &BTreeMap<String, String>,
        cancel: &tokio_util::sync::CancellationToken,
        on_progress: &mut dyn FnMut(tddy_spawn::git_progress::GitProgress),
    ) -> Result<(), String>;
}
