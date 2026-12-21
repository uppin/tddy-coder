# 2026-12-22 — Bazel: `tddy-subagent-worktree` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 4/11 (PR #1295, `feature/bazel-rust/process-libs`)

## Why it was deferred

`tddy-subagent-worktree` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-subagent-worktree`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-subagent-worktree/tests/caller_sync_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-subagent-worktree/tests/conversation_worktree_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-subagent-worktree/tests/diff_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-subagent-worktree/tests/range_pull_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-subagent-worktree/tests/reset_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-subagent-worktree/tests/run_in_conversation_acceptance.rs` | spawns a child process; runs git; uses excluded crate tddy-tool-engine |
| `packages/tddy-subagent-worktree/tests/subagent_lineage_acceptance.rs` | spawns a child process; runs git |

`bazel/acceptance/process-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
- **uses excluded crate tddy-tool-engine** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
- When `run_in_conversation_acceptance.rs` is re-enabled, also add `dev_deps = ["//packages/tddy-task", "//packages/tddy-tool-engine"]` to `packages/tddy-subagent-worktree/BUILD.bazel`: the crate's `BUILD.bazel` omits them because only that test imports them.
