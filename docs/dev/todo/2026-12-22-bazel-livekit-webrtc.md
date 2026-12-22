# 2026-12-22 — Bazel: LiveKit / webrtc crates

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

Native SDKs are out of this streak (operator, 2026-12-22). `webrtc-sys` downloads a prebuilt libwebrtc in its
build script (this host pins it through `LK_CUSTOM_WEBRTC` in `~/.cargo/config.toml`), `tddy-livekit`'s
`build.rs` adds `-ObjC` on macOS, and the LiveKit test crates (`tddy-livekit-testkit`,
`tddy-livekit-compat-tests`) need a LiveKit server container.

## What would close it

A crate_universe annotation for `webrtc-sys` (an `http_archive` of the pinned libwebrtc instead of the
download, `build_script_env`), the `-ObjC` link flag as a `select()`, then the LiveKit crates; the
container tests stay outside Bazel or run as `tags = ["requires-network", "no-sandbox"]`.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-coder-cli` | 25 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon` | 29 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-daemon-livekit` | 24 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-desktop` | 30 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-tauri-desktop.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-e2e` | 16 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-ios-emulator` | 16 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-livekit` | 14 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-livekit-compat-tests` | 1 | root | — |
| `tddy-livekit-screen-capture` | 15 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-livekit-testkit` | 1 | root | — |
| `tddy-rdp` | 16 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-remote-git-repo-cli` | 15 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-room-testkit` | 25 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-screenshare` | 15 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-session-sync-cli` | 15 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-tools-cli` | 25 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-vm-crates.md` |
| `tddy-vnc` | 16 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
