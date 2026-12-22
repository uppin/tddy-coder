# 2026-12-22 — Bazel: task, metrics, sandbox and the other process crates

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 4/11 (`process-libs`, #1295, base `domain-libs`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Six `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-task`, `tddy-sandbox`,
  `tddy-subagent-worktree` (on `//packages/tddy-fs`), `tddy-metrics` (on `//packages/tddy-limits`), and
  the bin-only `tddy-acp-stub` and `tddy-git-clone`.
- **`bazel/acceptance/process-libs.txt`** passes: 32/32 test targets; `--all` ✓ (4 lists).
- **Left out** (11 tests, one TODO per crate in `docs/dev/todo/2026-12-22-bazel-tests-*.md`): `tddy-task`
  `cancellation`, `tddy-metrics` `process_tree`, `tddy-sandbox` `context_manifest_acceptance`, seven
  `tddy-subagent-worktree` acceptance suites, `tddy-git-clone` `clone_helper`.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of each of the five crates that have
  one, including the bin-only ones (`src/main.rs`).
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lesson 18.
