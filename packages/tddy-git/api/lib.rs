//! The interface of `tddy-git`: the git plumbing port and the pure ref-name rule.
//!
//! The [`crate::api`] module holds what a caller of the git plumbing names without running any
//! of it: the [`GitPlumbing`](crate::api::GitPlumbing) port, whose methods spawn `git`, and the
//! pure [`local_branch_name_for_remote`](crate::api::local_branch_name_for_remote) rule.
//!
//! What runs stays out: the `git` command wrappers themselves are the implementation's;
//! `tddy-git` implements the port with its unit struct `GitCli` and re-exports this interface.
//!
//! This file is the crate root of the `tddy_git_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
