# 2026-12-22 — Bazel: `tddy-livekit-testkit` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 1/10 (`feature/bazel-rust-3/libwebrtc-livekit`, PR #1339) — build(bazel): pin prebuilt libwebrtc and build tddy-livekit and tddy-livekit-testkit

## Why it was deferred

`tddy-livekit-testkit` builds under Bazel and its non-Docker tests (`unique_room.rs`,
`livekit_tests_use_unique_rooms.rs`) run there. The container test below needs a running Docker daemon or a
host-provided LiveKit server (`LIVEKIT_TESTKIT_WS_URL`), which Bazel's hermetic sandbox does not expose (operator
decision 2026-12-23: exclude LiveKit container tests under Bazel; cargo still runs every one of them via
`./test -p tddy-livekit-testkit` and CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-livekit-testkit/tests/livekit_testkit_integration.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), requiring Docker/network outside Bazel's sandbox |

`bazel/acceptance/libwebrtc-livekit.txt` lists this file as `excluded` with this TODO;
`scripts/bazel-acceptance.sh` checks that this file names it.

## What would close it

Add per-test `test_tags` support to `tddy_rust_crate` and run LiveKit container suites with
`tags = ["requires-network", "no-sandbox"]` against a host Docker daemon or a pre-started
`LIVEKIT_TESTKIT_WS_URL` server, or replace container startup with a hermetic in-process LiveKit signalling stub.
