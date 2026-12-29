# 2026-12-29 — A change that only adds or moves crates of the workspace selects what it reaches

**Type:** CI

- `Cargo.lock` and the root `Cargo.toml` and `BUILD.bazel` no longer select every target when they differ only in
  lines about crates of this workspace and the workspace asks the same of every third-party crate
  (`scripts/workspace-lines.ts`, `docs/dev/guides/ci.md`).
- Such a change also runs the tests that read the whole workspace, the flat-dependency guard among them.
- A crate's `Cargo.toml` that asks for a new third-party feature selects every target, also when `Cargo.lock` does not
  change.
