# 2026-12-22 — Bazel: changeset, session-catalog, session-actions and session-worktree

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 8/11 (`session-libs`, #1299, base `restructure-git`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Four `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-changeset` (feature `test-support`, on
  because `tddy-session-worktree`'s tests need it), `tddy-session-catalog`, `tddy-session-actions`,
  `tddy-session-worktree`.
- **`bazel/acceptance/session-libs.txt`** passes: 33 test targets; `--all` ✓ (8 lists, 192 tests).
- **`tddy-zed-extensions` left out** (no `BUILD.bazel`): `wasmtime-c-api-impl`'s build script runs `cmake`,
  which the runner's `PATH` lacks; a hermetic cmake is a new dependency. `tddy-tools-cli` and
  `tddy-index-daemon` depend on it and are blocked the same way. Recorded in
  `docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md`.
- **Left out of the four crates:** one `tddy-changeset` and one `tddy-session-actions` test that import
  `tddy-testing-commons`, ten `tddy-session-worktree` tests that run git; one TODO per crate.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of each of the four crates.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 26–27.
