# 2026-12-22 — Bazel: `tddy-tool-engine` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-tool-engine` builds under Bazel. Every integration test runs but three, and the in-crate tests run (the `rg` and `ssh` files run under `--config=host-tools`, `#bazel-only-rust` 2/16). Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-tool-engine`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tool-engine/tests/start_session_args_parity.rs` | reads `packages/tddy-session-create-web/cypress/support/fixtures/start-session-tool-fields.json`; that web package has no `BUILD.bazel`, so the file is not in the runfiles |
| `packages/tddy-tool-engine/tests/worktree_tools_parity.rs` | reads `packages/tddy-web/cypress/support/fixtures/worktree-sort-order.json`: the same |
| `packages/tddy-tool-engine/tests/work_queue_vocabulary.rs` | asserts that the web package directories `tddy-workqueue-web` and `tddy-prstack-web` exist beside the crates: they are not in the runfiles |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **fixtures and directories of web packages** — a `BUILD.bazel` in `tddy-web`, `tddy-session-create-web`, `tddy-workqueue-web` and `tddy-prstack-web` exporting the fixture (or an `exports_files` of the file) as `test_data`; they come with the web packages' move onto Bazel, or sooner as a file-only package
- `tool_engine_acceptance.rs` came back with `tddy-session-lifecycle` (`#bazel-rust-3` 5/10, skill lesson 38): it is a `dev_deps` entry and the test runs under Bazel
