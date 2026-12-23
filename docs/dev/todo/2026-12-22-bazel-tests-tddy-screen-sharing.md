# 2026-12-22 — Bazel: `tddy-screen-sharing` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-screen-sharing` builds under Bazel and every integration test runs there (the five planned exclusions passed; `dead_vnc_service_removed` reads `tddy-daemon/src` and passes with `test_data = ["//:workspace-cargo-files"]`). Only the crate's own unit tests are left out. cargo still runs them (`./test -p tddy-screen-sharing`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-screen-sharing/src (unit tests)` | import `tddy-livekit` as a dev-dependency, which is not on Bazel — no `tddy-screen-sharing-unit` target |

## What would close it

- **uses excluded crate `tddy-livekit`** — comes back by itself when it is on Bazel (`2026-12-22-bazel-livekit-webrtc.md`): the node that moves it adds it to this crate's `dev_deps` and deletes `unit_tests = False` (skill lesson 38)
