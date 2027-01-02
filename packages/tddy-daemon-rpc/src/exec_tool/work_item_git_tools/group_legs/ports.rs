//! The group-session legs' late-bound ports (`#pr-groups` 5/5): how the spawn starts the session
//! and how the member-worktree leg reads the host's free space. Each has one production impl;
//! the acceptance suites attach their doubles through
//! [`crate::families::RpcHandlers::attach_group_session_start`] and
//! [`crate::families::RpcHandlers::attach_worktree_free_space`].

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;

use tddy_tool_engine_api::api::project_home::ProjectHomePort;
use tddy_tool_engine_api::api::start_ledger::{StartHandle, StartLedgerRecord};
use tddy_tool_engine_api::api::start_session_args::StartSessionArgs;

use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

/// How the spawn leg starts the group's session and reads its start: the daemon's start path,
/// late-bound ([`crate::families::RpcHandlers::attach_group_session_start`]) so a suite records the
/// [`StartSessionArgs`] instead of starting a real session.
#[async_trait]
pub trait GroupSessionStarts: Send + Sync {
    /// Begin the session `args` ask for in `project_id`, `home_session_id` its orchestrator.
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle>;

    /// The record of `start_id`, a start `home_session_id` asked for.
    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord>;
}

/// The daemon's own start path: the project-home port of the caller's home, whose session start
/// runs as the caller and records the start in its ledger.
pub(crate) struct HomeGroupSessionStarts {
    pub(in crate::exec_tool) home: DaemonProjectHome,
}

#[async_trait]
impl GroupSessionStarts for HomeGroupSessionStarts {
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        self.home
            .start_session(project_id, home_session_id, args)
            .await
    }

    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord> {
        self.home.get_session_start(home_session_id, start_id).await
    }
}

pub use crate::api::WorktreeFreeSpace;

/// The host's own measurement: `df -Pk` where the worktrees live — the same measurement the
/// Worktrees screen and the size calculator quote.
pub(crate) struct HostWorktreeFreeSpace {
    pub(crate) worktrees: Arc<dyn HostWorktrees>,
}

impl WorktreeFreeSpace for HostWorktreeFreeSpace {
    fn free_bytes(&self, path: &Path) -> Option<u64> {
        // The `.worktrees` directory lives inside the repository, so one filesystem holds both;
        // the repository root is the path that exists before the first worktree is created.
        self.worktrees
            .local_filesystem_space(path)
            .map(|space| space.free_bytes)
    }
}
