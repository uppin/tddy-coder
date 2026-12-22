# 2026-12-22 — Bazel: `tddy-bsp` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-bsp` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-bsp`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-bsp/tests/bsp_service_acceptance.rs` | needs docker |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **needs docker** — a container runtime is not available to Bazel tests; keep on cargo or tag `requires-network`/`no-sandbox` with a docker check
