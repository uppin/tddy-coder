# 2026-12-22 — Bazel: `tddy-daemon-extensions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 9/11 (PR #1300, `feature/bazel-rust/rpc-transports`)

## Why it was deferred

`tddy-daemon-extensions` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-daemon-extensions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-extensions/tests/livekit_is_a_satellite.rs` | uses excluded crate tddy-testing-commons |
| `packages/tddy-daemon-extensions/tests/telegram_is_a_satellite.rs` | uses excluded crate tddy-testing-commons |

`bazel/acceptance/rpc-transports.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate tddy-testing-commons** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
