//! Builder methods for the git/worktree/clone ports installed on [`DaemonSessionHost`].

use std::sync::Arc;

use crate::connection_service::DaemonSessionHost;

impl DaemonSessionHost {
    /// Substitute what clones a project during a session start's `STEP_CLONE` (builder).
    /// `None` (the default) uses the host's real clone backend.
    #[must_use]
    pub fn with_project_cloner(
        mut self,
        cloner: Arc<dyn tddy_agent_launch::project_cloner::ProjectCloner>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_project_cloner");
        self.installs.project_cloner = Some(cloner);
        self
    }

    /// Substitute what cuts a local session worktree during a session start (builder).
    /// `None` (the default) runs `create_session_worktree`.
    #[must_use]
    pub fn with_worktree_cut(
        mut self,
        worktree_cut: Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_worktree_cut");
        self.installs.worktree_cut = Some(worktree_cut);
        self
    }

    /// Substitute what runs project-home session git ops (`PushSessionBranch`, etc.) (builder).
    /// `None` (the default) runs `tddy_worktree_service::session_git_ops::run_git_op`.
    #[must_use]
    pub fn with_session_git_op_runner(
        mut self,
        runner: Arc<dyn tddy_worktree_service::session_git_ops::SessionGitOpRunner>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_session_git_op_runner");
        self.installs.session_git_op_runner = Some(runner);
        self
    }

    /// Measure session-start deadlines and cancel grace on `clock` instead of the runtime's
    /// (builder).
    #[must_use]
    pub fn with_start_clock(
        mut self,
        clock: Arc<dyn tddy_agent_launch::start_deadline::StartClock>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_start_clock");
        self.installs.start_clock = Some(clock);
        self
    }
}
