# 2026-12-22 — Bazel: `tddy-daemon-auth` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-daemon-auth` builds under Bazel. Every integration test runs but two, and the in-crate tests have no `-unit` target (`unit_tests = False`). Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-daemon-auth`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-auth/tests/cross_crate_session_token_acceptance.rs` | `error[E0433]`: `tddy_daemon_livekit` and `tddy_livekit` are not linked — they are not on Bazel |
| `packages/tddy-daemon-auth/tests/token_service_acceptance.rs` | the same: `tddy_daemon_livekit` and `tddy_livekit` are not on Bazel |
| `packages/tddy-daemon-auth/src (unit tests)` | import `tddy-daemon-livekit` and `tddy-livekit` as dev-dependencies — no `tddy-daemon-auth-unit` target |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **`tddy-daemon-livekit` / `tddy-livekit` not on Bazel** — both come back by themselves when those crates move: the node that moves them adds them to `dev_deps`, drops `unit_tests = False` and takes the two files out of `excluded_tests` (skill lesson 38). `tddy-livekit` is the one that needs the LiveKit native build, so it is the real cost.
