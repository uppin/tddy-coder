//! The key gate a [`DaemonSessionHost`] carries for the daemon's own git over SSH
//! (`#key-unlock` 5/7): installed by the composition root, read by the project and work-queue
//! handlers before they run git.

use std::sync::Arc;

use tddy_worktree_service_api::api::git_key_gate::GitKeyGate;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install the gate that settles a remote's SSH key before the daemon's own git runs
    /// (builder pattern).
    #[must_use]
    pub fn with_git_key_gate(mut self, gate: Arc<dyn GitKeyGate>) -> Self {
        self.installs.git_key_gate = Some(gate);
        self
    }

    /// This host's key gate, or `None` when the composition root installed none.
    pub fn git_key_gate(&self) -> Option<Arc<dyn GitKeyGate>> {
        self.installs.git_key_gate.clone()
    }
}
