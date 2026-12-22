# 2026-12-22 — Bazel: `tddy-tools` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-tools` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-tools`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tools/tests/git_ssh_unit.rs` | runs git |
| `packages/tddy-tools/tests/list_models_catalog.rs` | writes and runs an executable |
| `packages/tddy-tools/tests/session_action_jobs_acceptance.rs` | writes and runs an executable |
| `packages/tddy-tools/tests/session_action_pipeline_integration.rs` | writes and runs an executable |
| `packages/tddy-tools/tests/session_source_unit.rs` | spawns a child process |
| `packages/tddy-tools/tests/session_tool_stdio_rpc_dispatch.rs` | spawns a child process; runs a workspace binary |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
