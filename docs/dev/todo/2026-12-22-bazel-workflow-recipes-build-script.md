# 2026-12-22 — Bazel: tddy-workflow-recipes build script writes into its source tree

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

`packages/tddy-workflow-recipes/build.rs` validates `generated/` and writes `schema-manifest.json` and
`generated/*.rs` next to its sources. A Bazel action cannot write into the source tree, so the script
cannot run as a `cargo_build_script` unchanged. Restructuring it is outside a minimal Bazel layer.

## What would close it

Split the script: the generated files stay committed (cargo policy), Bazel only checks them —
a `genrule` / `rust_test` that regenerates into the output tree and diffs against the committed copy —
and the library compiles the committed files.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-agent-launch` | 26 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-cli-sessions` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder-cli` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon` | 29 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-livekit` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-rpc` | 28 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo-runner` | 21 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo-vm-service` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-desktop` | 30 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-tauri-desktop.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-e2e` | 16 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-host-roster` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-integration-tests` | 23 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-room-testkit` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-activity` | 23 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-agents` | 21 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-session-driver` | 27 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-files` | 20 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-session-lifecycle` | 27 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-split` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-telegram-control` | 28 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tools` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tools-cli` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-workflow-recipes` | 15 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
