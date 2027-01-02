//! Shared by the suites that build a recipe or its hooks without setting up a worktree.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_session_worktree_api::api::session_worktrees::SessionWorktreeSetup;

#[derive(Debug)]
struct UnusedWorktreeSetup;

impl SessionWorktreeSetup for UnusedWorktreeSetup {
    fn set_up_with_optional_chain_base(
        &self,
        _repo_root: &Path,
        _session_dir: &Path,
        _optional_chain_base_ref: Option<&str>,
    ) -> Result<PathBuf, String> {
        unreachable!("this test sets up no worktree")
    }
}

pub fn unused_worktree_setup() -> Arc<dyn SessionWorktreeSetup> {
    Arc::new(UnusedWorktreeSetup)
}
