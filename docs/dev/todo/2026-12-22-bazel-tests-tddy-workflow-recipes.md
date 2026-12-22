# 2026-12-22 — Bazel: `tddy-workflow-recipes` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 10/19 (`feature/bazel-rust-2/workflow-recipes`, PR #1312) — build(bazel): build tddy-workflow-recipes with Bazel, checking its generated files instead of rewriting them

## Why it was deferred

`tddy-workflow-recipes` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-workflow-recipes`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-workflow-recipes/tests/bugfix_reproduce_worktree.rs` | spawns a child process; runs git |
| `packages/tddy-workflow-recipes/tests/merge_pr_git_integration.rs` | spawns a child process; runs git |
| `packages/tddy-workflow-recipes/tests/merge_pr_skeleton_unit.rs` | spawns a child process; runs git |
| `packages/tddy-workflow-recipes/tests/pr_stack_pull_base_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-workflow-recipes/tests/pr_stack_realign_failure_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-workflow-recipes/tests/schema_validation_tests.rs` | reads sibling packages |

`bazel/acceptance/workflow-recipes.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
