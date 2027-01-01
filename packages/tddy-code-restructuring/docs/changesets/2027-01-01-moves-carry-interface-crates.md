# 2027-01-01 — A move carries the interface crates its code names

**Type:** Feature

`move_module_to_crate`, `move_cluster_to_crate` and `move_test_binary_to_crate` read which interface
crates (`//packages/x/api`, which have no `Cargo.toml`) the moved code names from the origin's
`BUILD.bazel`, and add their labels to the destination's: `deps`, or `dev_deps` when only tests name
them. Manifests stay the source for every crate that has one.

- Such a move was refused: "the moved module names `tddy_session_files_api`, which
  packages/tddy-session-files/Cargo.toml does not declare".
- An interface named only in a function body was not seen at all, so the destination's build file
  lacked it. It is carried now.
- A crate neither file declares is still refused, and the refusal names both files.

New module `crate_move/contract_crates.rs`. `repoint_facade_imports` still reads manifests only.
