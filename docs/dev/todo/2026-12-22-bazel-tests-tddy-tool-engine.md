# 2026-12-22 — Bazel: `tddy-tool-engine` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-tool-engine` builds under Bazel. Every integration test runs but seven, and the in-crate tests run. Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-tool-engine`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tool-engine/tests/grep_context_acceptance.rs` | `Grep: spawn failed: No such file or directory` — the Grep tool runs `rg` (ripgrep), which is not on the sandbox's `PATH` |
| `packages/tddy-tool-engine/tests/search_window_engine.rs` | the same: `rg` is a host tool |
| `packages/tddy-tool-engine/tests/remote_shell_exec_acceptance.rs` | `read_over_remote_shell_returns_the_file_written_on_the_target` runs the real `ssh` against the host alias `buildbox`: `ssh: Could not resolve hostname buildbox`. Not run under cargo here — CI's cargo run is the evidence for it |
| `packages/tddy-tool-engine/tests/start_session_args_parity.rs` | reads `packages/tddy-session-create-web/cypress/support/fixtures/start-session-tool-fields.json`; that web package has no `BUILD.bazel`, so the file is not in the runfiles |
| `packages/tddy-tool-engine/tests/worktree_tools_parity.rs` | reads `packages/tddy-web/cypress/support/fixtures/worktree-sort-order.json`: the same |
| `packages/tddy-tool-engine/tests/work_queue_vocabulary.rs` | asserts that the web package directories `tddy-workqueue-web` and `tddy-prstack-web` exist beside the crates: they are not in the runfiles |
| `packages/tddy-tool-engine/tests/tool_engine_acceptance.rs` | `error[E0433]`: `tddy_session_lifecycle` is not on Bazel |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **`rg` is a host tool** — ripgrep as a hermetic tool: an `http_archive` of a release binary (or an existing rules_rust-built `ripgrep` crate) as `data` of the two tests with `PATH` extended in `test_run_env`; the mechanism for a tool the tests start is `#bazel-rust-2` 4/19 (test-bins)
- **a real ssh alias** — pass the test its ssh as `data` through `SshShell::through(<fake ssh>, …)`, or make that test use the port's in-memory double like its neighbours (`#bazel-rust-2` 5/19 (process-tests))
- **fixtures and directories of web packages** — a `BUILD.bazel` in `tddy-web`, `tddy-session-create-web`, `tddy-workqueue-web` and `tddy-prstack-web` exporting the fixture (or an `exports_files` of the file) as `test_data`; they come with the web packages' move onto Bazel, or sooner as a file-only package
- **uses excluded crate `tddy-session-lifecycle`** — comes back with that crate (skill lesson 38)
