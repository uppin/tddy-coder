//! The port a git operation on a target session's worktree runs through (`#project-home` 7/7).

use tddy_worktree_service_rules::session_git_ops::{
    GitOp, GitOpError, GitOpOutcome, PushIdentity,
};
use tddy_worktree_service_rules::session_target::SessionTarget;

/// Runs a [`GitOp`] on a target session's worktree under its [`PushIdentity`].
///
/// Production leaves the host's slot unwired and calls `run_git_op` of the implementation
/// directly; a test installs a double (or a recording wrapper delegating to it) to observe the
/// resolved identity without a git hook.
pub trait SessionGitOpRunner: Send + Sync {
    fn run_git_op(
        &self,
        target: &SessionTarget,
        op: GitOp,
        push_identity: &PushIdentity,
    ) -> Result<GitOpOutcome, GitOpError>;
}
