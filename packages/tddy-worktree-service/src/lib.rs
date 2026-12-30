//! The git worktrees a daemon serves: listing them, cleaning and removing them, sizing them,
//! restoring one for a session and reading files out of one — served as `worktree.WorktreeService`.
//!
//! Split out of `the pre-unbundle monolithic RPC coordinate` by `#unbundle` node 1. None of these nine methods
//! routes to a peer: a worktree is a directory on the daemon that holds it, and there is no
//! `daemon_instance_id` on any request here to route by.

pub use api::branch_intent;
pub use tddy_worktree_service_api::api;

pub mod base_freshness;
pub mod base_sync_cache;
pub mod bazel_cache;
pub mod branch_owner;
pub mod filesystem_space;
pub mod git_key_gate;
pub mod home_worktree;
pub mod primary_checkout_claim;
pub mod pull_request_view;
pub mod remote_git_service;
pub mod session_git_ops;
pub mod session_target;
pub mod target_worktree_stats;
pub mod target_worktrees;
pub mod worktree_files;
pub mod worktree_loss;
pub mod worktree_measurement;
pub mod worktree_removed_marker;
pub mod worktree_sync;
pub mod worktrees;

pub mod service;
mod service_helpers;
pub mod stream;
/// Shared test helpers, ungated like `tddy_daemon::test_util` is: the integration suites in
/// `tests/` reach for them, and a `#[cfg(test)]` module is invisible from there.
pub mod test_util;
mod worktree_diff;
mod worktree_sizes;
mod worktree_stats_cache;

pub use service::{NoSessionRooms, WorktreeHostPorts, WorktreeRoomCloser, WorktreeServiceImpl};
pub use stream::{worktree_file_frames, MpscResultStream, MpscWorktreeStatsStream};
