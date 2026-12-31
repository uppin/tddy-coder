//! The rules of `tddy-worktree-service` that start no process: the values and decisions its callers
//! share with it, with disk reached only through the filesystem port.
//!
//! What runs git, walks a tree or drives a target stays in `tddy-worktree-service`, behind the ports
//! of its interface.

pub mod branch_owner;
pub mod files;
pub mod loss;
pub mod pack_execution;
pub mod primary_checkout_claim;
pub mod removal;
pub mod removed_marker;
pub mod session_git_ops;
pub mod session_target;
pub mod sizes;
