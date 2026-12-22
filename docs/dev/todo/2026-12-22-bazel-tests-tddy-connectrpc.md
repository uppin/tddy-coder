# 2026-12-22 — Bazel: `tddy-connectrpc` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 9/11 (PR #1300, `feature/bazel-rust/rpc-transports`)

## Why it was deferred

`tddy-connectrpc` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-connectrpc`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-connectrpc/tests/acceptance.rs` | uses excluded crate tddy-service |

`bazel/acceptance/rpc-transports.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate tddy-service** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
