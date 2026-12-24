# 2026-12-22 — Bazel: LiveKit / webrtc crates

**Category:** Future enhancement
**Source:** `#bazel-rust` 1/11 (PR #1292, `feature/bazel-rust/bootstrap`) — the crates the streak leaves outside Bazel

## Why it was deferred

Native SDKs are out of this streak (operator, 2026-12-22). `webrtc-sys` downloads a prebuilt libwebrtc in its
build script (this host pins it through `LK_CUSTOM_WEBRTC` in `~/.cargo/config.toml`), `tddy-livekit`'s
`build.rs` adds `-ObjC` on macOS, and the LiveKit test crates (`tddy-livekit-testkit`,
`tddy-livekit-compat-tests`) need a LiveKit server container.

## What is closed

`#bazel-rust-3` 1/10 pinned the prebuilt libwebrtc (`bazel/libwebrtc.bzl`, the `webrtc-sys` `crate.annotation` in `MODULE.bazel`),
added the macOS `-ObjC` link argument, and moved `tddy-livekit` and `tddy-livekit-testkit` onto Bazel. What remains here is the crates
that reach them and the LiveKit *server* tests (a container is a host service).

## What would close it

The two native SDKs are the whole of what is left of the Rust workspace: see [`2026-12-22-bazel-rust-3-native-sdks.md`](./2026-12-22-bazel-rust-3-native-sdks.md) for the order and what releases each.

A crate_universe annotation for `webrtc-sys` (an `http_archive` of the pinned libwebrtc instead of the
download, `build_script_env`), the `-ObjC` link flag as a `select()`, then the LiveKit crates; the
container tests stay outside Bazel or run as `tags = ["requires-network", "no-sandbox"]`.

## Crates

A crate is listed under every cause it reaches; it can move to Bazel once every TODO naming it is closed.
"Wave" is its wave in the workspace dependency graph (`cargo metadata`, normal + build dependencies).

| Crate | Wave | Here because | Also blocked by |
|---|---|---|---|
| `tddy-coder-cli` | 25 | root | — |
| `tddy-daemon` | 29 | root | — |
| `tddy-daemon-livekit` | 24 | root | — |
| `tddy-desktop` | 30 | root | `2026-12-22-bazel-tauri-desktop.md` |
| `tddy-e2e` | 16 | root | — |
| `tddy-ios-emulator` | 16 | root | — |
| `tddy-livekit-compat-tests` | 1 | root | — |
| `tddy-livekit-screen-capture` | 15 | root | — |
| `tddy-rdp` | 16 | root | — |
| `tddy-remote-git-repo-cli` | 15 | root | — |
| `tddy-room-testkit` | 25 | root | — |
| `tddy-screenshare` | 15 | root | — |
| `tddy-session-sync-cli` | 15 | root | — |
| `tddy-tools-cli` | 25 | root | — |
| `tddy-vnc` | 16 | root | — |
