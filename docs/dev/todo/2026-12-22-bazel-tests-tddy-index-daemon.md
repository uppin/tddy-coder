# 2026-12-22 — Bazel: `tddy-index-daemon` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-index-daemon` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-index-daemon`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-index-daemon/tests/activity_log_acceptance.rs` | runs a workspace binary |
| `packages/tddy-index-daemon/tests/code_index_service_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-index-daemon/tests/detached_daemon_production.rs` | spawns a child process; runs a workspace binary; writes and runs an executable |
| `packages/tddy-index-daemon/tests/dual_transport_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-index-daemon/tests/extension_anchors.rs` | reads sibling packages |
| `packages/tddy-index-daemon/tests/extension_readiness.rs` | runs a workspace binary |
| `packages/tddy-index-daemon/tests/extension_references.rs` | spawns a child process; runs a workspace binary; runs git; reads sibling packages |
| `packages/tddy-index-daemon/tests/extension_verify.rs` | runs a workspace binary |
| `packages/tddy-index-daemon/tests/language_servers_on_first_use_acceptance.rs` | spawns a child process; runs a workspace binary; runs git; reads sibling packages |
| `packages/tddy-index-daemon/tests/live_plans_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-index-daemon/tests/ping_answers_only_a_live_listener.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-index-daemon/tests/root_progress_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-index-daemon/tests/spawn_record_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-index-daemon/tests/tree_changes_acceptance.rs` | runs a workspace binary |
| `packages/tddy-index-daemon/tests/wait_heartbeat_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
