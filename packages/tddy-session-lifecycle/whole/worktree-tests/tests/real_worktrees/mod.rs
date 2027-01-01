//! The worktree operations the daemon's runtime installs, for the hosts these suites build.

// Each suite uses the constructor its own hosts need.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::TestDaemon;
use tddy_worktree_service::host_worktrees::GitHostWorktrees;

/// `host`, removing, reading and snapshotting worktrees with git, as a running daemon does.
pub fn with_real_worktrees(host: DaemonSessionHost) -> DaemonSessionHost {
    host.with_host_worktrees(Arc::new(GitHostWorktrees))
        .with_host_git(Arc::new(tddy_git::GitCli))
}

/// The test daemon over `sessions_base`, working worktrees with git.
pub fn test_service(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    sandbox_ports: tddy_sandbox_contract::ports::SandboxPorts,
) -> TestDaemon {
    tddy_session_lifecycle::test_util::test_service(fs, sessions_base, sandbox_ports)
        .with_host_worktrees(Arc::new(GitHostWorktrees))
        .with_host_git(Arc::new(tddy_git::GitCli))
}
