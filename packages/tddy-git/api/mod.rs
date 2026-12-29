//! The git plumbing port and the pure ref-name and worktree-path rules of a git caller.

mod plumbing;
mod refs;
mod worktree;

pub use plumbing::{GitPlumbing, GitRemoteSshEnv, WorktreeInfo};
pub use refs::{
    local_branch_name, local_branch_name_for_remote, slugify_for_branch,
    validate_chain_pr_integration_base_ref, validate_integration_base_ref,
    DOCUMENTED_DEFAULT_INTEGRATION_BASE_REF, FALLBACK_DEFAULT_INTEGRATION_BASE_REF,
};
pub use worktree::{home_checkout_session_id, is_home_checkout, worktree_dir};
