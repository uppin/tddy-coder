# Changeset: Bazel for the Rust crates — build tddy-testing-commons and re-enable the tests it blocked

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure) + Refactor (two modules leave `tddy-testing-commons`)
**Complexity**: 4 — a crate split touching ~15 consumers' manifests, one new Bazel crate, six re-enabled tests
**Snapshot mode:** full
**Branch**: `feature/bazel-rust/testing-commons` (base `feature/bazel-rust/core-crates`, #1302) · **Title**: `build(bazel): build tddy-testing-commons with Bazel and re-enable the tests it blocked (#bazel-rust 12/12)`

## Summary and background

`tddy-testing-commons` is the one crate the first eleven nodes left off Bazel, and five crates' tests are
excluded only because they import it. It was off because it depends on `tddy-service` (protobuf codegen build
script), `tddy-sandbox-runner` and `tddy-sandbox-darwin` — none on Bazel.

Reading the code: only `sandbox_session_channel` (`SandboxSessionChannelHost`) imports the runner and the
darwin crate; `sandbox_fixtures` uses `std`, `libc` and `serde_json`; `tddy-service` is not imported at all.
`sandbox_fixtures` is used by about ten light crates (`process_is_alive`: screen-sharing, supervisor,
session-lifecycle; `write_exec_plan*`: daemon-sandbox, integration-tests, sandbox-darwin; the probe scripts:
session-lifecycle).

## Decisions (orchestrator, operator, 2026-12-22)

- Both modules leave `tddy-testing-commons`, with **no re-export shim**; every consumer's `Cargo.toml`
  dev-dependency and `use` path is repointed.
- **Split in two so light crates do not inherit the heavy graph** (operator: "your call, state it in the PR"):
  - `packages/tddy-sandbox-fixtures` — `sandbox_fixtures` (`std` + `libc` + `serde_json`): goes on Bazel.
  - `packages/tddy-sandbox-testkit` — `sandbox_session_channel` (`tddy-sandbox-runner`,
    `tddy-sandbox-darwin`, tokio, bytes, async-trait): stays off Bazel, joins the protobuf-codegen TODO.
- `tddy-service` is dropped from `tddy-testing-commons` (unused); so are the runner and darwin crates.
- The code move is its own commit, before the Bazel commit. Moved with the restructure engine where it can;
  a hand move is approved if the engine refuses (recorded as a TODO and a skill lesson).

## Responsibility

- the two new crates, the moved modules and every repointed consumer (own commit, `Cargo.lock` included)
- `packages/tddy-testing-commons/BUILD.bazel`, `packages/tddy-sandbox-fixtures/BUILD.bazel`
- re-enable in Bazel every excluded test whose **only** blocker was `tddy-testing-commons`:
  `tddy-workflow-engine` (in-crate tests — drop `unit_tests = False` — and `branch_worktree_intent_red`,
  `changeset_demo_workflow_acceptance`, `post_workflow_pr_elicitation_merge_red`), `tddy-changeset`
  `session_repo_root_resolution_acceptance`, `tddy-session-actions` `session_action_resolve_unit`
- `tddy-daemon-extensions`' two satellite tests stay excluded: `dependency_graph::WorkspaceGraph` runs
  `cargo metadata`, and there is no cargo on the hermetic PATH. Their TODO is narrowed, not resolved
- `bazel/acceptance/testing-commons.txt`, TODO files updated (✅ RESOLVED HERE where closed), the skill's lessons

## Boundaries

- No change to `tddy-service` or to any crate's production code beyond `use` paths of the moved items.
- No Bazel target for `tddy-sandbox-testkit`; no CI job; no `MODULE.bazel` change beyond what a new crate needs.

## Dependencies

| Node | What it delivers | How this PR consumes it |
|---|---|---|
| `n11` #1302 core-crates | `//packages/tddy-core` | `tddy-testing-commons` depends on `tddy-core` |
| `n8`–`n10` | changeset, session-actions, workflow-engine BUILD files | their excluded tests and `unit_tests = False` are removed here |

## Placement

**Streak:** `#bazel-rust` — n12 of 12 · **Base:** `feature/bazel-rust/core-crates`
