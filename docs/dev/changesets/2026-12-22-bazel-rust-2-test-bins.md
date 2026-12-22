# 2026-12-22 — Bazel: test-bins

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 4/19 (`test-bins`, #1319, stack `git-seam` position 2 of 7, on `feature/bazel-rust-2/git-seam`)

- **Macro, `bazel/rust.bzl`:** `test_bins = {"<bin>": "<label>"}` (default empty, so no existing caller changes): each label joins every test target's `data`;
  `CARGO_BIN_EXE_<bin>` is set in the tests' `rustc_env` to `$(rootpath <label>)`; a label named like its binary also sets `TDDY_WORKSPACE_BIN_DIR` to its package for
  `workspace_bin`, and the macro fails if those span two packages.
- **21 test files leave `excluded_tests`** in six crates: `tddy-lsp` (12), `tddy-askpass`, `tddy-workspace-bins`, `tddy-stdio`, `tddy-agent-backend` (3 ACP driver tests, via `tddy-acp-stub`),
  `tddy-code-restructuring` (3). Their 21 `excluded` lines left `runtime-libs`, `leaf-crates`, `rpc-transports`, `agent-backend` and `restructure-git`; four TODOs deleted
  (lsp, askpass, stdio, workspace-bins), two narrowed (agent-backend, code-restructuring); the zed-extensions TODO now names `test_bins`.
- **Rust (cargo-neutral, test support):** `tddy_workspace_bins::absolute_program` (two cargo tests) at the sites where a test gives `fake_lsp` another working directory
  (`tddy-lsp` `server_body_test`, `server_start_failure_test`, `spawn_observer_test`; `tddy-code-restructuring` `cancellation_acceptance`, `silent_server_acceptance`);
  `tddy-lsp` and `tddy-code-restructuring` take `tddy-workspace-bins` as a dev-dependency (`Cargo.toml`, `Cargo.lock`). `workspace_bins_acceptance` accepts a test executable that sits
  directly in the output directory as well as cargo's `deps/`.
- **List:** `bazel/acceptance/test-bins.txt` (21 targets); `--all` passes. **Stressed:** the 21 targets 20× parallel sandboxed, uncached, under load: 0 failures.
- Skill lesson 46; guide § Conventions documents `test_bins`.
