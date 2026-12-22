//! Diffs, patches, ignore rules and history queries (`#bazel-rust-2` 13/19): `diff`, `apply`, `check-ignore`, `rev-list`, `merge-base`, `read-tree`, `diff-tree`.

use crate::{Context, GlobalOptions, Subcommand};

pub(crate) fn run(sub: Subcommand, globals: &GlobalOptions, args: &[String], ctx: &Context) -> i32 {
    // TODO(git-stub-diff): implement
    let _ = (globals, args, ctx);
    todo!("git {sub:?}")
}
