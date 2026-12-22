//! Merges, rebases and stashes (`#bazel-rust-2` 16/19): `merge`, `rebase`, `stash`.

use crate::{Context, GlobalOptions, Subcommand};

pub(crate) fn run(sub: Subcommand, globals: &GlobalOptions, args: &[String], ctx: &Context) -> i32 {
    // TODO(git-stub-merge): implement
    let _ = (globals, args, ctx);
    todo!("git {sub:?}")
}
