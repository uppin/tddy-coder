# 2026-12-22 — Bazel: `tddy-daemon-auth` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-daemon-auth` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-daemon-auth`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-auth/tests/auth_storage_posture_warning_acceptance.rs` | writes and runs an executable |
| `packages/tddy-daemon-auth/tests/cross_crate_session_token_acceptance.rs` | uses excluded crate tddy-daemon-livekit |
| `packages/tddy-daemon-auth/tests/login_time_token_store_is_retired.rs` | reads sibling packages |
| `packages/tddy-daemon-auth/tests/token_service_acceptance.rs` | uses excluded crate tddy-daemon-livekit |
| `packages/tddy-daemon-auth/src (unit tests)` | uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
