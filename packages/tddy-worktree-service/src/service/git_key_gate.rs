//! The key gate a [`WorktreeServiceImpl`] carries for the daemon's own git (`#key-unlock` 5/7):
//! installed by the composition root, read by the worktree-sync handlers before they run git.

use std::sync::Arc;

use tddy_worktree_service_api::api::git_key_gate::GitKeyGate;

use super::WorktreeServiceImpl;

impl WorktreeServiceImpl {
    /// Settle a session remote's SSH key through `gate` before `PullWorktree` and `PushWorktree`
    /// run git, asking the caller (`#key-unlock` 5/7).
    #[must_use]
    pub fn with_git_key_gate(mut self, gate: Arc<dyn GitKeyGate>) -> Self {
        self.git_key_gate = Some(gate);
        self
    }
}
