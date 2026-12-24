# 2026-12-24 — Bazel for the Rust crates, streak 3 (1/10): pinned libwebrtc, tddy-livekit and tddy-livekit-testkit

**Type:** Feature (build infrastructure)

`#bazel-rust-3` 1/10 (PR #1339). `bazel/libwebrtc.bzl` pins the four host libwebrtc archives (`webrtc-a545de4`) by SHA-256;
`//bazel:libwebrtc` selects the host's and exposes `WEBRTC_DIR`; the `webrtc-sys` annotation in `MODULE.bazel` passes it as
`LK_CUSTOM_WEBRTC` and as `compile_data`, sets `CXXFLAGS=-std=c++20`, and patches two dangling `OUT_DIR` symlinks away
(`bazel/webrtc-sys-out-dir.patch`); the `cxx` annotation replaces `cxx_cc` so Bazel's include check accepts an Xcode SDK.
`platforms` and `rules_cc` are new `bazel_dep`s (operator-approved 2026-12-23). `tddy-livekit` and `tddy-livekit-testkit` moved to
`_ON_BAZEL` (the testkit's Docker integration test is the one exclusion); `tddy_rust_crate` gained `lib_compile_data`; the
`tddy-screen-sharing`, `tddy-session-files` and `tddy-worktree-service` unit tests that waited for `tddy-livekit` run again.

Beyond the planned Bazel files, two `tddy-worktree-service` tests (`primary_checkout_claim`) now canonicalize their temporary
directory, because macOS reaches it through the `/var` symlink and the function's contract takes a canonical path; they failed the
same way under cargo on macOS.

Evidence: `bazel/acceptance/libwebrtc-livekit.txt` passes (11 tests); the four `tddy-livekit` tests pass 20 runs at 8 jobs;
`scripts/bazel-acceptance.sh --all` ran 1200 tests and three unrelated ones (`tddy-process-capture:test-tree_capture`,
`tddy-daemon-sandbox-unit`, `tddy-tools:test-session_tool_stdio_rpc_dispatch`) failed under full load and passed alone.
Negative controls: a planted `std::fs::read` fails `test-fs_port` naming the line; without `LK_CUSTOM_WEBRTC` and with the sandbox's
network off the build script fails on the pinned URL (with the network on it downloads silently — lesson 65).

Resolved backlog entries: `2026-12-22-bazel-tests-tddy-screen-sharing` and `2026-12-22-bazel-tests-tddy-session-files` (deleted);
`2026-12-22-bazel-tests-tddy-worktree-service`, `2026-12-22-bazel-livekit-webrtc` and `2026-12-22-bazel-rust-3-native-sdks` narrowed.
Lesson: `.agents/skills/migration-to-bazel/SKILL.md` lesson 65.
