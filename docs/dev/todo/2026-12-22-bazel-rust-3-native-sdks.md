# 2026-12-22 — Bazel: the native-SDK crates (LiveKit / webrtc, Tauri)

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

After `#bazel-rust-2` 19/19 every Rust crate whose dependencies are all non-native is on Bazel. What is left is **20 crates**, and every one of
them reaches `tddy-livekit` (the LiveKit SDK, whose `webrtc-sys` needs a prebuilt libwebrtc) — or, for `tddy-desktop`, Tauri:

- LiveKit / webrtc: `tddy-livekit-compat-tests`, `tddy-livekit-screen-capture`, `tddy-screenshare`, `tddy-rdp`, `tddy-vnc`,
  `tddy-ios-emulator`, `tddy-e2e`, `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli`,
  `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-telegram-control`, `tddy-daemon` (all on Bazel now).
- Tauri: `tddy-desktop/src-tauri` (and `tddy-desktop`, which also reaches LiveKit).

The causes are in [`2026-12-22-bazel-livekit-webrtc.md`](./2026-12-22-bazel-livekit-webrtc.md) and [`2026-12-22-bazel-tauri-desktop.md`](./2026-12-22-bazel-tauri-desktop.md); the
protobuf/codegen and VM causes of `#bazel-rust` 1/11 are closed (`tddy-index-daemon` and the VM libraries are on Bazel).

## What would close it

In this order — each step releases the crates after it:

1. **libwebrtc** — ✅ done in `#bazel-rust-3` 1/10 (PR #1339): `tddy-livekit` and `tddy-livekit-testkit` are on Bazel. Originally: a `crate.annotation` for `webrtc-sys` (an `http_archive` of the libwebrtc this host pins through `LK_CUSTOM_WEBRTC`, `build_script_env`), as `#bazel-rust-2` 19/19
   did for cmake: a pinned download, no host path. Then `tddy-livekit` (its `build.rs` adds `-ObjC` on macOS: a `select()` linkopt).
2. **the crates that only wait on `tddy-livekit`** — ✅ done: `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli` (and `tddy-coder-cli` from step 3) in `#bazel-rust-3` 3/12 (`#1341`), and `tddy-screenshare` (+ `:api`), `tddy-rdp` (+ `whole/`), `tddy-vnc` (+ `whole/`), `tddy-ios-emulator` (+ `whole/`), `tddy-livekit-screen-capture` in `#bazel-rust-3` 4/12 (`#1342`).
   `tddy-tools-cli` also releases the tests that need the `tddy-tools` binary (`tddy-daemon-sandbox`, `tddy-sandbox-app`, `tddy-agent-launch`).
3. **`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-telegram-control`, `tddy-coder-cli`, `tddy-daemon`**, in that order.
   (`tddy-daemon-livekit` and `tddy-room-testkit` are on Bazel as of #1340, which also released `tddy-agent-launch`'s `session_git_identity`.)
   `tddy-telegram-control` (+ `tddy-telegram/api`, `tddy-telegram-control/api`) is on Bazel as of `#bazel-rust-3` 8/12 (`#1346`), all 26 suites hermetic.
   `tddy-daemon` is on Bazel as of `#bazel-rust-3` 9/12 (`#1347`): the library, `bin-tddy-daemon`, the unit target and 41 integration suites, all hermetic; its 7 LiveKit-container suites are excluded (step 4). Step 3 is done.
4. **the LiveKit server tests** (`tddy-livekit-testkit`, `tddy-livekit-compat-tests`, `tddy-e2e`) — the crates themselves are on Bazel as of `#bazel-rust-3` 6/12 (`#1344`; `tddy-e2e` needs no container, `tddy-livekit-compat-tests`' 25 container suites are excluded): a LiveKit container is a host service — run them as
   `tags = ["requires-network", "no-sandbox"]` or leave them to cargo (an operator decision, as for QEMU).
5. **Tauri** (`tddy-desktop`): `tauri_build` and `tauri build` drive cargo themselves; at most the Rust library half under Bazel, the web bundle as a filegroup input.
