# 2027-01-01 — A crate a move creates joins the root build file's lists

**Type:** Feature

`move_module_to_crate` and `move_cluster_to_crate` with `name` add the Cargo crate they create to the lists
the root `BUILD.bazel` keeps. The crate built without them, but the flat-dependency guard failed until two
lines were written by hand.

- New module `crate_move/package_lists.rs`: a crate under `packages/` joins `_ON_BAZEL`; a part of a crate
  joins `FLAT_DEPENDENCY_PACKAGES` and `workspace-cargo-files`. The entry of a new interface is written by it
  too, in place of `new_interface.rs`'s own code.
- The crate's class in `tools/flat-dependencies/crates.json` stays with the author.
