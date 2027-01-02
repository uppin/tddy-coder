# 2027-01-02 — restructure gaps met while moving items for flat-t4 84a

**Category:** Future enhancement
**Source:** changeset `2027-01-02-flat-t4-daemon-rpc-2` (PR #1717). Reported to the engine session.

Deferred because each is a change to the restructure engine, not to the crates the PR moves. Related:
[`move_item` names a crate its callers do not declare](2027-01-01-restructure-move-item-names-a-crate-the-caller-does-not-declare.md).

- `move_module_to_crate` into an `api/` directory refuses a module whose inline tests need a dev crate an `:api` target cannot be given.
- After that move, an untracked test file written by hand for those tests was not re-pointed, and the tree did not compile.
- `check --deep` refuses a `move_item` into a module an earlier operation of the same plan creates, though `apply` performs it.
- `move_item` re-points callers to crates their packages do not declare, copies the source's whole `use` header (unused imports are left),
  and leaves the moved type's `impl` blocks behind.
- `--items` refuses items that are not adjacent.
- The analyzer grew by about 5G per operation of a three-operation `move_module_to_crate` plan and was killed by the 20G guard during the third
  (`h2 protocol error: error reading a body from connection`).
- The index daemon does not answer `SIGTERM` while its compile gate runs `bazel`.
