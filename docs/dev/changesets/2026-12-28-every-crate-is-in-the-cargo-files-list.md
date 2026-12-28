# 2026-12-28 — Every crate is in the list of Cargo files

- `scripts/workspace-cargo-files.test.ts` compares the crates of `//:workspace-cargo-files`, written by hand in the root
  `BUILD.bazel`, with the `members` of the root `Cargo.toml`, and names the line to add or to remove. It runs in the
  `Generated code` check. Before, a forgotten nested crate showed only as failing `cargo metadata` tests in one of the
  test shards.
