# 2026-12-22 — Bazel: `tddy-build` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Why it was deferred

`tddy-build` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-build`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-build/tests/build_acceptance.rs` | writes and runs an executable |
| `packages/tddy-build/tests/build_tools_acceptance.rs` | writes and runs an executable |
| `packages/tddy-build/tests/example_pipeline.rs` | writes and runs an executable |

`bazel/acceptance/codegen.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
