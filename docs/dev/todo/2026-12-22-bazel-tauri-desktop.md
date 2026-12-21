# 2026-12-22 — Bazel: Tauri desktop crate

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

Tauri is out of this streak (operator, 2026-12-22). `packages/tddy-desktop/src-tauri/build.rs` runs `tauri_build`
(ACL manifest, embedded config, the web bundle), and `tauri build` drives cargo itself for bundling and
signing; there is no maintained Bazel rule.

## What would close it

Keep the Tauri build on cargo; at most build the Rust library half under Bazel once its LiveKit
dependency builds, with the web bundle as a filegroup input.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-desktop` | 30 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-vm-crates.md` |
