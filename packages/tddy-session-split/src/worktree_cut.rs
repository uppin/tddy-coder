//! Port for cutting a local session worktree during a session start.
//!
//! Production leaves the host's slot `None`, which runs
//! [`crate::service_util::create_session_worktree`]. A test installs a double to hold, observe or
//! wrap a cut without a `.git/hooks/post-checkout` script.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tddy_git_exec_contract::GitProgram;

use tddy_rpc::Status;

/// Cuts a local session worktree from `repo_root` into `session_dir`, optionally based on
/// `base_ref`.
#[async_trait::async_trait]
pub trait WorktreeCut: Send + Sync {
    async fn cut(
        &self,
        timeout: Duration,
        op_label: &'static str,
        repo_root: &Path,
        session_dir: &Path,
        base_ref: Option<String>,
        os_user: &str,
    ) -> Result<PathBuf, Status>;
}

/// The cut to make: the repository, the session it is for, what to base it on, and whose it is.
pub struct WorktreeCutRequest<'a> {
    pub repo_root: &'a Path,
    pub session_dir: &'a Path,
    pub base_ref: Option<String>,
    pub os_user: &'a str,
}

/// Cut a local worktree through `port` when installed, or through
/// [`crate::service_util::create_session_worktree`] otherwise.
#[allow(clippy::too_many_arguments)]
pub async fn run_worktree_cut(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    port: Option<&Arc<dyn WorktreeCut>>,
    timeout: Duration,
    op_label: &'static str,
    request: WorktreeCutRequest<'_>,
) -> Result<PathBuf, Status> {
    let WorktreeCutRequest {
        repo_root,
        session_dir,
        base_ref,
        os_user,
    } = request;
    match port {
        Some(custom) => {
            custom
                .cut(timeout, op_label, repo_root, session_dir, base_ref, os_user)
                .await
        }
        None => {
            crate::service_util::create_session_worktree(
                git,
                fs,
                timeout,
                op_label,
                repo_root,
                session_dir,
                base_ref,
                os_user,
            )
            .await
        }
    }
}
