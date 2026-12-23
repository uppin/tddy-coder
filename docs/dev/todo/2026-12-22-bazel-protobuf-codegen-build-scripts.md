# 2026-12-22 — Bazel: crates behind the protobuf/codegen build scripts

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

The operator left hard `build.rs` / protobuf codegen for later (planning interview, 2026-12-22). `#bazel-rust` took
`tddy-rpc`'s one-proto script (`#bazel-rust 6/11`); `#bazel-rust-2` 2/19 (PR #1307) took `tddy-supervisor`, `tddy-build` and
`tddy-service` (`build_deps`, `build_script_srcs`); `#bazel-rust-2` 9/19 (PR #1311) took `tddy-terminal-rpc` (`build_deps = ["//packages/tddy-codegen"]`,
`protoc = True`: its tonic pass writes into `OUT_DIR/tonic_terminal_session/` and the descriptor set beside it — both reach the library under Bazel). One
script remains: `tddy-index-daemon` runs prost with `tddy_codegen::TddyServiceGenerator` (a workspace build-dependency) plus a second tonic pass into its
own module.

## What would close it

Run it as a `cargo_build_script` through `tddy_rust_crate`'s build-script options, with `build_deps = ["//packages/tddy-codegen"]`,
`protoc = True`, as `tddy-terminal-rpc` does. `tddy-index-daemon` is `#bazel-rust-2` 19/19 (`zed-cmake`), which also moves the crates that waited on it.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed. Only the crates that
still reach `tddy-index-daemon` are listed: the others waited on `tddy-service`, `tddy-supervisor` or
`tddy-build`, which are on Bazel. "Wave" is the crate's wave in the workspace dependency graph (`cargo metadata`, normal + build
dependencies), as of `#bazel-rust` 12/12.

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-agent-launch` | 26 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-cli-sessions` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder-cli` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon` | 29 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-rpc` | 28 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-desktop` | 30 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-tauri-desktop.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-index-daemon` | 14 | root | — |
| `tddy-lsp-executor` | 15 | depends on it | — |
| `tddy-sandbox-app` | 23 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-driver` | 27 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-lifecycle` | 27 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-split` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-telegram-control` | 28 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tools` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tools-cli` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
