# 2026-12-22 — Bazel: `tddy-build-typescript` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 7/19 (`feature/bazel-rust-2/service-clients`, PR #1310) — build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel

## Why it was deferred

`tddy-build-typescript` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-build-typescript`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-build-typescript/tests/example_monorepo.rs` | spawns a child process |

`bazel/acceptance/service-clients.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
