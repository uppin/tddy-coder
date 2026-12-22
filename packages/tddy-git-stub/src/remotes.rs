//! Local-path remotes (`#bazel-rust-2` 11/19): `remote`, `push`, `fetch`, `clone`, `ls-remote`, `pull`.

use crate::{Context, GlobalOptions, Subcommand};

pub(crate) fn run(sub: Subcommand, globals: &GlobalOptions, args: &[String], ctx: &Context) -> i32 {
    // TODO(git-stub-remotes): implement
    let _ = (globals, args, ctx);
    todo!("git {sub:?}")
}
