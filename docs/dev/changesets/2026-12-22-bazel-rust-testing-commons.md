# 2026-12-22 — Bazel: tddy-testing-commons and the tests it blocked

**Type:** Feature (build infrastructure) and Refactor (two modules leave `tddy-testing-commons`)
**Streak:** `#bazel-rust` 12/12 (`testing-commons`, #1304, base `core-crates`)

- **Split (own commit, moved with the restructure engine, then hand-corrected):** `sandbox_fixtures` →
  `packages/tddy-sandbox-fixtures` (`std`, `libc`, `serde_json`; on Bazel); `sandbox_session_channel` →
  `packages/tddy-sandbox-testkit` (`tddy-sandbox-runner`, `tddy-sandbox-darwin`; off Bazel, in the protobuf-codegen
  TODO). No re-export: six crates' dev-dependencies and sixteen files' `use` paths repointed; `tddy-testing-commons`
  drops `tddy-service` (unused), the runner and the darwin crate. `Cargo.lock` updated. The engine's gaps are
  `docs/dev/todo/2026-12-22-restructure-move-module-to-crate-leaves-the-origin-wired.md`.
- **Macro:** `tddy_rust_crate(test_run_env = {…})`, the tests' run-time environment, in its own commit.
- **Rust:** `tddy-testing-commons`' `dependency_graph` resolves a relative `CARGO` to an absolute path before running
  cargo elsewhere. cargo-neutral; `cargo test -p tddy-testing-commons --lib dependency_graph` passes.
- **Two `BUILD.bazel` files** and `bazel/acceptance/testing-commons.txt`: 9 targets; `--all` ✓ (12 lists, 299 tests).
- **Re-enabled:** `tddy-workflow-engine`'s in-crate tests (`unit_tests = False` dropped) and its three
  `testing-commons` integration tests; `tddy-changeset` `session_repo_root_resolution_acceptance`;
  `tddy-session-actions` `session_action_resolve_unit`. Their three TODO files are deleted.
- **Still left out:** `tddy-daemon-extensions`' two satellite tests: `WorkspaceGraph::load()` runs `cargo metadata`
  over the real workspace; the TODO says how it closes as crates come onto Bazel.
- **Checked:** a planted `std::fs::read` fails `tddy-workflow-engine`'s `fs_port` guard; `bazel query` of the
  `rust_test` targets of the six crates matches the list; `cargo check --all-targets` over the new crates,
  `tddy-testing-commons` and the six repointed crates is clean.
- **Skill:** [`migration-to-bazel`](../../.agents/skills/migration-to-bazel/SKILL.md) states the aim (all code on
  Bazel) and lessons 35–38.
