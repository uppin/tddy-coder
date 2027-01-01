# 2027-01-01 — A module moves into a crate that depends on the one it leaves

**Type:** Fix

`move_module_to_crate` and `move_cluster_to_crate` with `reexport: none`, into a crate that used the moving
module, wrote a tree that does not build, and `check --deep` reported nothing:

- the destination gained a dependency on itself, in its `Cargo.toml` (`path = ""`) and its `BUILD.bazel`;
- its library's callers named the module by the crate's own extern name, which does not resolve there.

The destination's library now names it through `crate::` (`Destination::path_written_in`), its tests, examples,
benches and binaries through the extern name, and a crate is never given a dependency on itself.

Resolves the backlog entry *`move_module_to_crate` into a crate that already depends on the origin leaves a
broken tree* (2027-01-01).
