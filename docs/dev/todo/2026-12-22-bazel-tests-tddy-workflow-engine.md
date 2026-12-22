# 2026-12-22 — Bazel: `tddy-workflow-engine` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 10/11 (PR #1301, `feature/bazel-rust/agent-backend`)

## Why it was deferred

`tddy-workflow-engine` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-workflow-engine`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-workflow-engine/src (unit tests)` | uses excluded dev-dependency tddy-testing-commons |
| `packages/tddy-workflow-engine/tests/branch_worktree_intent_red.rs` | uses excluded crate tddy-testing-commons |
| `packages/tddy-workflow-engine/tests/changeset_demo_workflow_acceptance.rs` | uses excluded crate tddy-testing-commons |
| `packages/tddy-workflow-engine/tests/post_workflow_pr_elicitation_merge_red.rs` | uses excluded crate tddy-testing-commons |

`bazel/acceptance/agent-backend.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate tddy-testing-commons** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
- **uses excluded dev-dependency tddy-testing-commons** — build the excluded crate it uses under Bazel first (see the cause TODOs `docs/dev/todo/2026-12-22-bazel-*.md`), then add the test.
