//! Diffs, patches, ignore rules and history queries (`#bazel-rust-2` 13/19).
//!
//! `read-tree` stays in [`crate::commands`] (the remotes node owns it); this node extends its flags
//! there when the index-based diffs need more than `read-tree -u --reset`.

pub(crate) mod apply;
pub(crate) mod binpatch;
mod check_ignore;
mod diff;
pub(crate) mod merge_base;
mod rev_list;
pub(crate) mod xdiff;

use crate::cx::Cx;
use crate::fail::{Fail, R};
use crate::Subcommand;

pub(crate) use apply::merge3_labeled;
pub(crate) use diff::stat_between;
pub(crate) use xdiff::is_binary;

pub(crate) fn run_cx(sub: Subcommand, cx: &Cx, args: &[String]) -> R<()> {
    match sub {
        Subcommand::RevList => rev_list::run(cx, args),
        Subcommand::MergeBase => merge_base::run(cx, args),
        Subcommand::CheckIgnore => check_ignore::run(cx, args),
        Subcommand::Diff => diff::run(cx, args),
        Subcommand::Apply => apply::run(cx, args),
        // Nothing in the workspace runs `diff-tree`; it refuses rather than guessing.
        Subcommand::DiffTree => Err(Fail::refuse("`git diff-tree` is not in the contract")),
        _ => unreachable!("commands::run routes only diff-family subcommands here"),
    }
}
