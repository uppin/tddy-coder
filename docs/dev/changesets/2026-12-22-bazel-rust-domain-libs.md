# 2026-12-22 — Bazel: seven domain library crates

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 3/11 (`domain-libs`, #1294, base `leaf-crates`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, runner or CI change.

- **Seven `BUILD.bazel` files**, each one `tddy_rust_crate` call depending on `//packages/tddy-fs`:
  `tddy-log`, `tddy-graph`, `tddy-workflow`, `tddy-agent-skills`, `tddy-credentials`,
  `tddy-code-analysis`, `tddy-usage`.
- **`tddy_rust_crate(test_data = …)`** (`bazel/rust.bzl`, own commit, default empty): labels of files a
  test reads from another package. `tddy-usage` uses it for the agent specs its binding tests parse.
- **`packages/tddy-coding-agent-specs/BUILD.bazel`**: a `filegroup` of `specs/*.yaml` only; the crate
  moves to Bazel in a later node, which adds its own call to this file.
- **`bazel/acceptance/domain-libs.txt`** passes: 28/28 test targets; `--all` ✓ (45 tests). No test is
  excluded.
- **Checked:** a planted `std::fs::read` fails every one of the seven crates' `fs_port` guards under
  Bazel.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 16–17.
