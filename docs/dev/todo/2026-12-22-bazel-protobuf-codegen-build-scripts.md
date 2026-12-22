# 2026-12-22 — Bazel: crates behind the protobuf/codegen build scripts

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

The operator left hard `build.rs` / protobuf codegen for later (planning interview, 2026-12-22); the streak only took
`tddy-rpc`'s one-proto script (`#bazel-rust 6/11`, protoc from BCR `toolchains_protoc`). These five scripts
go further: `tddy-supervisor`, `tddy-terminal-rpc` and `tddy-index-daemon` run prost with
`tddy_codegen::TddyServiceGenerator` (a workspace build-dependency) plus, for the last two, a second tonic
pass into its own module; `tddy-build` compiles its action/cache protos with enum-string config;
`tddy-service` compiles three descriptor batches plus a tonic adapter and patches prost's output
(`packages/tddy-service/build.rs`).

## What would close it

Run each as a `cargo_build_script` through the build-script option of `tddy_rust_crate` (`#bazel-rust 6/11`),
with `//packages/tddy-codegen` and `all_crate_deps(build = True)` as build deps and `PROTOC` from the
protoc toolchain; check that `tddy-service`'s output patching and `tddy-terminal-rpc`'s OUT_DIR
subdirectories survive the sandbox. Start with `tddy-supervisor` (24 lines).

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-accounts` | 14 | depends on it | — |
| `tddy-acp` | 17 | depends on it | — |
| `tddy-agent-launch` | 26 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-app-debug` | 19 | depends on it | — |
| `tddy-bsp` | 23 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-build` | 4 | root | — |
| `tddy-build-buildroot` | 5 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-build-docker` | 5 | depends on it | — |
| `tddy-build-qemu` | 5 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-build-rust` | 5 | depends on it | — |
| `tddy-build-typescript` | 5 | depends on it | — |
| `tddy-cli-sessions` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coder-cli` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-coding-subagent` | 17 | depends on it | — |
| `tddy-daemon` | 29 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-auth` | 18 | depends on it | — |
| `tddy-daemon-kernel` | 17 | depends on it | — |
| `tddy-daemon-livekit` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-rpc` | 28 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-sandbox` | 22 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo-runner` | 21 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-demo-vm-service` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-desktop` | 30 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-tauri-desktop.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-discovery` | 16 | depends on it | — |
| `tddy-e2e` | 16 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-github` | 14 | depends on it | — |
| `tddy-github-inbox` | 15 | depends on it | — |
| `tddy-host-roster` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-host-service` | 19 | depends on it | — |
| `tddy-index-daemon` | 14 | root | — |
| `tddy-integration-tests` | 23 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-ios-emulator` | 16 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-livekit` | 14 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-livekit-screen-capture` | 15 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-lsp-executor` | 15 | depends on it | — |
| `tddy-model-registry` | 20 | depends on it | — |
| `tddy-projects` | 14 | depends on it | — |
| `tddy-rdp` | 16 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-remote-git-repo` | 14 | depends on it | — |
| `tddy-remote-git-repo-cli` | 15 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-room-testkit` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-sandbox-app` | 23 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-sandbox-darwin` | 21 | depends on it | — |
| `tddy-sandbox-qemu` | 21 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-sandbox-runner` | 20 | depends on it | — |
| `tddy-sandbox-testkit` | 22 | depends on it (through `tddy-sandbox-runner` and `tddy-sandbox-darwin`) | — |
| `tddy-screen-sharing` | 20 | depends on it | — |
| `tddy-screenshare` | 15 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-service` | 13 | root | — |
| `tddy-session-activity` | 23 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-agents` | 21 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-session-driver` | 27 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-files` | 20 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-session-lifecycle` | 27 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-split` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-session-sync` | 14 | depends on it | — |
| `tddy-session-sync-cli` | 15 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-session-tool-client` | 15 | depends on it | — |
| `tddy-spawn` | 18 | depends on it | — |
| `tddy-supervisor` | 5 | root | — |
| `tddy-telegram` | 18 | depends on it | — |
| `tddy-telegram-control` | 28 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-terminal-rpc` | 18 | root | — |
| `tddy-tool-engine` | 19 | depends on it | — |
| `tddy-tools` | 24 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tools-cli` | 25 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-tui-testkit` | 14 | depends on it | — |
| `tddy-vm` | 20 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-vm-build` | 21 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-vm-testkit` | 21 | depends on it | `2026-12-22-bazel-vm-crates.md` |
| `tddy-vnc` | 16 | depends on it | `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-work-queue` | 16 | depends on it | — |
| `tddy-workflow-recipes` | 15 | depends on it | `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-worktree-service` | 18 | depends on it | — |
