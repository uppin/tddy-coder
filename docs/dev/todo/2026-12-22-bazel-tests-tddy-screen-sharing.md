# 2026-12-22 — Bazel: `tddy-screen-sharing` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-screen-sharing` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-screen-sharing`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-screen-sharing/tests/bridge_readiness_acceptance.rs` | spawns a child process |
| `packages/tddy-screen-sharing/tests/dead_vnc_service_removed.rs` | reads sibling packages |
| `packages/tddy-screen-sharing/tests/host_desktop_sign_in_acceptance.rs` | spawns a child process |
| `packages/tddy-screen-sharing/tests/ios_simulator_targets_acceptance.rs` | spawns a child process |
| `packages/tddy-screen-sharing/tests/x11_channels_acceptance.rs` | spawns a child process |
| `packages/tddy-screen-sharing/src (unit tests)` | uses excluded crate tddy-livekit |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
