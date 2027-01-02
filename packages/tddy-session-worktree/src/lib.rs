//! A session's git worktree: creating and reusing it, the integration base it is cut from, the
//! chain base a stacked child inherits from its parent, and the base sync that keeps it current.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.
//!
//! The `git` plumbing is the [`GitPlumbing`](tddy_git_api::api::GitPlumbing) port of
//! `tddy-git/api`, passed in by the wiring; the pure git rules are that interface's free
//! functions, named there directly — this crate no longer re-exports `tddy-git`.

pub use tddy_session_worktree_api::api;

pub mod base_sync;
pub mod chain_base_off_worker;
pub use chain_base_off_worker::resolve_chain_base_ref_off_worker;
pub mod git_head;
mod persisted_integration_base;
pub mod session_chain;
pub mod session_worktree_git;
mod session_worktrees;
pub mod worktree;
pub use session_worktrees::{git_session_worktree_setup, GitSessionWorktrees};

// The changeset and session layout a worktree is recorded in, named at the `crate::` paths these
// modules used inside `tddy-core`.
use tddy_changeset_api::api::{branch_worktree_intent, changeset, session_lifecycle, store};
use tddy_session_store_api::api::error::WorkflowError;

pub use crate::session_worktree_git::SpawnedBranch;
pub use session_chain::{
    classify_stack_parent_route, integrate_chain_base_into_session_worktree_bootstrap,
    parent_owns_a_work_queue, resolve_chain_base_for_session_spawn, resolve_chain_base_ref,
    resolve_chain_integration_base_ref_from_parent_session_on, select_worktree_base_ref,
    spawn_chain_child_worktree, work_item_for_spawn, ChainParent, WorkQueueParentRoute,
};
pub use worktree::{
    resolve_persisted_worktree_integration_base_for_session,
    resolve_persisted_worktree_integration_base_for_session_with_ssh_env,
    setup_worktree_for_session, setup_worktree_for_session_with_integration_base,
    setup_worktree_for_session_with_integration_base_and_ssh_env,
    setup_worktree_for_session_with_optional_chain_base,
    setup_worktree_for_session_with_optional_chain_base_and_ssh_env,
    setup_worktree_for_session_with_ssh_env,
};
