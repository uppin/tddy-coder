# 2026-12-22 — Bazel: VM / QEMU crates

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

VMs and QEMU are out of this streak (operator, 2026-12-22). Their tests boot QEMU guests, bind fixed ports and
need cloud images (`./vm-tests`), and the crates also sit behind the protobuf build scripts.

## What would close it

After the protobuf TODO closes: build the libraries; keep the guest-booting tests outside Bazel.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-agent-launch` | 26 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-bsp` | 23 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-build-buildroot` | 5 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-build-qemu` | 5 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-cli-sessions` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-coder` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-coder-cli` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-daemon` | 29 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-daemon-livekit` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-daemon-rpc` | 28 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-daemon-sandbox` | 22 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-demo` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-demo-runner` | 21 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-demo-vm-service` | 24 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-desktop` | 30 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-tauri-desktop.md` |
| `tddy-host-roster` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-room-testkit` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-sandbox-app` | 23 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-sandbox-qemu` | 21 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-session-activity` | 23 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-session-driver` | 27 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-session-lifecycle` | 27 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-session-split` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-telegram-control` | 28 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-tools` | 24 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md` |
| `tddy-tools-cli` | 25 | depends on it | `2026-12-22-bazel-protobuf-codegen-build-scripts.md`, `2026-12-22-bazel-workflow-recipes-build-script.md`, `2026-12-22-bazel-livekit-webrtc.md` |
| `tddy-vm` | 20 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-vm-build` | 21 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
| `tddy-vm-testkit` | 21 | root | `2026-12-22-bazel-protobuf-codegen-build-scripts.md` |
