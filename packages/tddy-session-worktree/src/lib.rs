//! A session's git worktree: creating and reusing it, the integration base it is cut from, the
//! chain base a stacked child inherits from its parent, and the base sync that keeps it current.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.

pub use tddy_session_worktree_api::api;

pub mod base_sync;
pub mod chain_base_off_worker;
pub use chain_base_off_worker::resolve_chain_base_ref_off_worker;
pub mod git_head;
mod persisted_integration_base;
pub mod session_chain;
pub mod worktree;

// The changeset and session layout a worktree is recorded in, named at the `crate::` paths these
// modules used inside `tddy-core`.
use tddy_changeset_api::api::{branch_worktree_intent, changeset, session_lifecycle, store};
use tddy_session_store_api::api::error::WorkflowError;

pub use session_chain::{
    classify_stack_parent_route, integrate_chain_base_into_session_worktree_bootstrap,
    parent_owns_a_work_queue, resolve_chain_base_for_session_spawn, resolve_chain_base_ref,
    resolve_chain_integration_base_ref_from_parent_session_on, select_worktree_base_ref,
    spawn_chain_child_worktree, work_item_for_spawn, SpawnedBranch, WorkQueueParentRoute,
};
#[allow(deprecated)]
pub use worktree::DOCUMENTED_DEFAULT_INTEGRATION_BASE_REF;
pub use worktree::{
    create_worktree_on, detect_default_remote_name, fetch_chain_pr_integration_base_with_ssh_env,
    fetch_integration_base, fetch_integration_base_with_ssh_env, fetch_origin_master,
    fetch_origin_master_with_ssh_env, fetch_ref_for_workflow_with_ssh_env,
    fetch_selected_branch_before_checkout_with_ssh_env, home_checkout_session_id, is_home_checkout,
    list_recent_remote_branches, list_recent_remote_branches_skip, list_worktrees,
    local_branch_name, local_branch_name_for_remote, push_new_branch_to_origin,
    push_new_branch_to_origin_with_ssh_env, push_new_branch_to_remote,
    push_new_branch_to_remote_with_ssh_env, remove_worktree_on,
    resolve_default_integration_base_ref, resolve_default_integration_base_ref_with_remote,
    resolve_default_integration_base_ref_with_remote_and_ssh_env,
    resolve_default_integration_base_ref_with_ssh_env,
    resolve_persisted_worktree_integration_base_for_session,
    resolve_persisted_worktree_integration_base_for_session_with_ssh_env, set_git_network_timeout,
    set_git_ssh_command, setup_remote_worktree, setup_worktree_for_session,
    setup_worktree_for_session_with_integration_base,
    setup_worktree_for_session_with_integration_base_and_ssh_env,
    setup_worktree_for_session_with_optional_chain_base,
    setup_worktree_for_session_with_optional_chain_base_and_ssh_env,
    setup_worktree_for_session_with_ssh_env, validate_chain_pr_integration_base_ref,
    validate_integration_base_ref, worktree_dir, worktree_path_for_branch, GitRemoteSshEnv,
    WorktreeInfo, FALLBACK_DEFAULT_INTEGRATION_BASE_REF,
};
