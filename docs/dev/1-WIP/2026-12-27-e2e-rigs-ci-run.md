# Changeset: Build the programs under test once and run the e2e rigs against them

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — CI workflow, its selection scripts and the Bazel macro together
**Snapshot mode:** full
**PR title**: `ci: build the programs under test once and run the e2e rigs against them (#e2e-rigs 6/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-ci-run-initial-discovery.md](./2026-12-27-e2e-rigs-ci-run-initial-discovery.md)

## Summary

CI lints the `e2e` targets and neither links nor runs them. After this change: a change to a program under test or to a rig runs the rigs that use it.

## Responsibility

- The `e2e` tag comes from the package class, not from a word in the file name.
- The guard refuses an `e2e` target outside a rig package.
- The changed-code jobs of CI build the programs under test once and run the hermetic rigs against them.

## Boundaries

- The LiveKit and VM jobs: they stay switched off until their own turn in the operator's list.
- The shape of the compile, lint and test jobs (#1446, #1469, #1497).

## Placement

**Streak:** `#e2e-rigs` — n6 of 6
**Unit:** stack `coder-rig` — position 4 of 4 (n1 · n4 · n5 · **n6**)
**Base:** `feature/e2e-rigs/livekit-rig` (n5)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** it runs the rigs n1 and n4 deliver, and it can require the class of every `e2e` target only once n5 has moved the last one

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1, n4, n5 | the rig packages | the job runs them | change a suite |

**Outside the streak:** #1469 (six shards for the changed tests) is on `master` and in this branch. #1497 (the lint in six shards) changes `scripts/bazel-changed.ts` and its tests too: whichever lands second is rebased.

## Draft PR contract

The first push of this PR, not its deliverable: the guard test for the tag, and the script tests that pin the job.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no — the job runs the suites of n1 and n4, and the changed-code jobs of #1446 must have merged
**Concurrent with:** nothing
**Blocks:** nothing

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ⚠ DURING — CI checks only the changed Rust code; bring the other checks back one at a time — [`2026-12-27-ci-runs-only-the-changed-rust-code.md`](../todo/2026-12-27-ci-runs-only-the-changed-rust-code.md)

This node does the `e2e` half of its row 2. The tests that need something of the host (tag `external`) stay off.

## Technical Changes

### Design notes (2026-12-28, against `b49ff5d28`)

- **What is tagged today:** `_e2e_tags` in `bazel/rust.bzl` tags by the words of a file name, and by the package `packages/tddy-e2e`, a crate node 5 removed. The coder rig sets the tag by hand.
- **After:** a test is `e2e` exactly when its package has the class `e2e_rig`. The package says so with `e2e_rig = True`, and the guard compares that with the class, in both directions. No test outside the rigs has `e2e` in its name any more (#1451), so no test starts to run because of this.
- **Selection:** a rig runs when it changed itself, or when a changed file is part of a program it starts. "Part of" follows Bazel's inputs, because a changed `.proto` counts and is no Rust source. Documentation and tests of a package are inputs too, so they are left out by their path.
- **No lint for it:** a rig that only runs because its program changed is not linted again.
- **Programs built once:** a rig's programs are `data`. Bazel builds each of them once in a run, however many suites start it.
- **LiveKit suites** (`packages/tddy-e2e/livekit`) stay out: tag `external`, row 10 of the operator's list.
- **`tddy-coder`'s own dependencies and build time** are the concern of `#flat-deps`, not of this node.

### State A (Current)

CI lints the `e2e` targets and neither links nor runs them.

### State B (Target)

A change to a program under test or to a rig runs the rigs that use it.

## Acceptance Tests

- `tools/flat-dependencies/guard_test.py` — an `e2e` target outside a rig package is a problem
- `scripts/bazel-affected.test.ts` — the selection of rigs for a changed program
- `scripts/bazel-changed.test.ts` — the test run no longer leaves out `e2e`; a change with nothing to lint

## Scope

- [ ] **Implementation**: the responsibilities above
- [ ] **Testing**: every suite named above passes
- [ ] **Measured**: how many crates are part of a rig's program, and what the rigs add to a CI run
- [ ] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md`

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-ci-run-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
