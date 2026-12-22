# 2026-12-22 — Bazel: `tddy-model-registry` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-model-registry` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-model-registry`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` | uses excluded crate tddy-daemon; uses excluded crate tddy-session-lifecycle |
| `packages/tddy-model-registry/tests/model_registry_store_unit.rs` | writes and runs an executable |
| `packages/tddy-model-registry/src (unit tests)` | uses excluded crate tddy-daemon |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
