# 2026-12-25 — Bazel for the Rust crates, streak 3 (3/10): the LiveKit client CLIs and multi-package test_bins staging

**Type:** Feature (build infrastructure)

`#bazel-rust-3` 3/10 (PR #1341). `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli` and `tddy-coder-cli` moved to
`_ON_BAZEL` (4 wiring crates; no allowlist row). `bazel/bin_dir.bzl`'s `workspace_bin_dir` rule and `tddy_rust_crate(stage_test_bins)`
stage `<name>` symlinks to binaries of several packages into one `TDDY_WORKSPACE_BIN_DIR`; `tddy-integration-tests`' ACP test runs again
with `tddy-coder` and `tddy-acp-stub` together.

Rust edits (tests only, cargo-neutral): 50 `cargo_bin_cmd!`/`CARGO_BIN_EXE_*` sites take `tddy_workspace_bins::absolute_program`, a
stub-git path in `restructure_verify_extension` is made absolute, `session_hook_cli` compares parsed JSON (serde_json `preserve_order`
differs between cargo and Bazel), and `tddy-coder-cli`'s fixed temp directory names carry the process id. `tddy-workflow-recipes`
gains a `generated-files` filegroup.

Evidence: `bazel/acceptance/livekit-clis.txt` passes except `//tools/flat-dependencies:guard_test`, whose nine problems are
`#1357`'s own (none names these crates); the four crates and the ACP test pass 20 runs at 8 jobs; the rule list equals
`bazel query 'kind(rust_test, ...)'`; a planted `std::fs::read` fails `tddy-tools-cli:test-fs_port`.
No test is excluded. Lesson 72 of `.agents/skills/migration-to-bazel/SKILL.md`.
