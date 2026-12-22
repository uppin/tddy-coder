# 2026-12-22 — Bazel: `tddy-session-actions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 8/11 (PR #1299, `feature/bazel-rust/session-libs`)

## Why it was deferred

`tddy-session-actions` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-session-actions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-actions/tests/session_action_resolve_unit.rs` | uses excluded crate tddy-testing-commons |

`bazel/acceptance/session-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate tddy-testing-commons** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
