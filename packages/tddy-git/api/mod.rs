//! The git plumbing port and the pure ref-name and worktree-path rules of a git caller.

mod refs;
mod worktree;

pub use refs::{
    local_branch_name, local_branch_name_for_remote, slugify_for_branch,
    validate_chain_pr_integration_base_ref, validate_integration_base_ref,
    FALLBACK_DEFAULT_INTEGRATION_BASE_REF,
};
// The port and the values it names are a contract, so the port's test double can name them.
pub use tddy_git_contract::{
    home_worktree_path, session_home_worktree_path, session_home_worktrees_root, BaseFreshness,
    CutBase, HomeWorktreeCut, HomeWorktreeError, RefreshRefusal, CUT_BASE_BEHIND_ARGS,
    CUT_BASE_COMMIT_ARGS,
};
pub use tddy_git_contract::{GitPlumbing, GitRemoteSshEnv, WorktreeInfo};
pub use worktree::{home_checkout_session_id, is_home_checkout, worktree_dir};
