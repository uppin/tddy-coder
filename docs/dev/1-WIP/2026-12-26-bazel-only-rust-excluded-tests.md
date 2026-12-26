# Changeset: Run the last hermetic tests Bazel left out, in seven crates

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — seven crates and web fixture packages, integration tests
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 5/16
**PR:** [#1401](https://github.com/uppin/tddy-coder/pull/1401)

## Initial Discovery

[2026-12-26-bazel-only-rust-excluded-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-excluded-tests-initial-discovery.md)

## Affected Packages

- **tddy-subagent-worktree** (`packages/tddy-subagent-worktree`): 7 git files run on the stub
- **tddy-session-worktree** (`packages/tddy-session-worktree`): 2 files run
- **tddy-integration-tests** (`packages/tddy-integration-tests`): 3 git files run on the stub
- **tddy-tool-engine** (`packages/tddy-tool-engine`): 3 files read web fixtures as data
- **tddy-sandbox** (`packages/tddy-sandbox`): `context_manifest_acceptance` runs
- **tddy-sandbox-testkit** (`packages/tddy-sandbox-testkit`): `sandbox_runner_behavior_acceptance` runs
- **tddy-session-activity** (`packages/tddy-session-activity`): one skipped in-crate test runs

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-excluded-tests.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-excluded-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

Each of the 17 files is a hermetic target. `excluded` lines remain only for LiveKit, rust-analyzer and VM suites, which other nodes of this streak own.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 17 excluded files and one skipped test need no host capability: they lack a declared binary, a fixture owned by a web package, or a route to the stub git that did not exist when they were left out.

## Responsibility

This PR owns:

- the `BUILD.bazel` files that export fixtures from `tddy-web`, `tddy-session-create-web` and `tddy-workqueue-web`
- the 17 files' Bazel targets
- an order-independent assertion in `tddy-session-activity`'s cursor post-tool-use test

## Boundaries

This PR does not touch:

- building any web package with Bazel
- tests that need a host tool, LiveKit, rust-analyzer or qemu

## Placement

**Streak:** `#bazel-only-rust` — 5 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- No new interface: the acceptance lists and `BUILD.bazel` files are the surface, and the tests say what they must hold

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-subagent-worktree.md` (deleted)

All seven files run.

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-session-worktree.md` (deleted)

Both remaining files run.

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-integration-tests.md` (deleted)

All three files run.

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-session-activity.md` (deleted)

The assertion no longer depends on key order.

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-sandbox.md` (deleted)

The file runs.

### ⚠ DURING — [2026-12-14-ci-did-not-run-start-session-args-parity.md](../todo/2026-12-14-ci-did-not-run-start-session-args-parity.md)

This node puts that suite in Bazel's run. The entry asks why the cargo leg did not run it on #1238, which this node does not answer: it stays open.

### ⚠ DURING — [2026-12-22-bazel-tests-tddy-tool-engine.md](../todo/2026-12-22-bazel-tests-tddy-tool-engine.md)

Three of its six files are this node's, the other three are capability-tests'. This node's rows are removed; whichever of the two lands second deletes the file.

### ⚠ NARROWED — [2026-12-22-bazel-tests-tddy-sandbox-darwin.md](../todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md)

The file runs on Linux. It was first seen failing on macOS, where the fixed test has not been run.

## What the run found

- Only 9 of the 17 files were left out of Bazel. The other 8 (six in `tddy-subagent-worktree`,
  `unified_chain_base_resolution`, `context_manifest_acceptance`) already had a target and a `test` line in another
  list; only their `excluded` line and TODO row were stale.
- No helper bypassed `tddy-git-exec` any more, and the stub refused nothing: `tddy-git-stub` is unchanged.
- The three integration files failed 18, 13 and 17 times in 20: fixed `/tmp` fixture paths, deleted by a concurrent run.
- The demo-TUI runner test started a runfiles-relative binary from the context dir. No jail is involved: it runs the
  runner in-process.
- `run_in_conversation_acceptance` in its own crate adds two deep-to-deep test edges, which
  `//tools/flat-dependencies:guard_test` refuses. It is now in `tddy-subagent-worktree/whole/wiring-tests`.

## Scope

- [x] Export the web fixtures from file-only `BUILD.bazel` packages and give them to the three tool-engine files as `test_data`.
- [x] Run the 12 git files on the stub; fix the helper that bypasses `tddy-git-exec`, or extend the stub where it refuses.
- [x] Declare the binaries the two sandbox files start.
- [x] Compare parsed JSON values in the session-activity test and drop the skip.
- [x] Run each with `--runs_per_test=20` before removing its `excluded` line.
- [x] Delete the TODO files this closes.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

The TODO files name each cause. Two git causes are out of date: the stub now has remotes, diffs and merges.

### State B (Target)

Each of the 17 files is a hermetic target. `excluded` lines remain only for LiveKit, rust-analyzer and VM suites, which other nodes of this streak own.

### Delta (What's Changing)

- **tddy-subagent-worktree** (`packages/tddy-subagent-worktree`): 7 git files run on the stub
- **tddy-session-worktree** (`packages/tddy-session-worktree`): 2 files run
- **tddy-integration-tests** (`packages/tddy-integration-tests`): 3 git files run on the stub
- **tddy-tool-engine** (`packages/tddy-tool-engine`): 3 files read web fixtures as data
- **tddy-sandbox** (`packages/tddy-sandbox`): `context_manifest_acceptance` runs
- **tddy-sandbox-testkit** (`packages/tddy-sandbox-testkit`): `sandbox_runner_behavior_acceptance` runs
- **tddy-session-activity** (`packages/tddy-session-activity`): one skipped in-crate test runs
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Export the web fixtures from file-only `BUILD.bazel` packages and give them to the three tool-engine files as `test_data`.
2. [x] Run the 12 git files on the stub; fix the helper that bypasses `tddy-git-exec`, or extend the stub where it refuses.
3. [x] Declare the binaries the two sandbox files start.
4. [x] Compare parsed JSON values in the session-activity test and drop the skip.
5. [x] Run each with `--runs_per_test=20` before removing its `excluded` line.
6. [x] Delete the TODO files this closes.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-excluded-tests.test.ts`
  - line 14: leave out no git worktree test
  - line 24: leave out no tool-engine test that reads a web package's fixture
  - line 34: leave out no sandbox test that needs only a declared binary
  - line 43: %s gives its fixtures to the Rust tests that read them
  - line 51: skips no in-crate test under Bazel


## Technical Debt & Production Readiness

In `2026-12-22-bazel-tests-tddy-sandbox-darwin.md`: the runner behaviour test is unconfirmed on macOS, and its failures
print nothing because the in-process runner replaces the panic hook.

## Decisions & Trade-offs

- Fixtures are exported, not copied: a copy would drift from the web test that owns it. Each goes to the one test that
  reads it (`per_test_data`).
- `work_queue_vocabulary` also gets `//:workspace-cargo-files` and a new `//:js-package-manifests`: the runfiles hold
  only declared files, so without them its "must be absent" half would pass whatever the checkout holds. Checked: with a
  temporary `packages/tddy-prstack-web/package.json` it fails.
- `run_in_conversation_acceptance` moved to a new tests-only part, `tddy-subagent-worktree/whole/wiring-tests`, the
  place `docs/dev/guides/flat-dependencies.md` names. Alternatives: `MAY_STAY` rows (they only shrink), or
  `tddy-integration-tests` (also tests-only, already over the size limit). The crate drops its `tddy-tool-engine` and
  `tddy-task` dev-dependencies; `Cargo.lock` was edited by hand.
- No test is tagged `cgroups` or `host-tools`: none starts a jail or needs a host tool.
- `sandbox-darwin`'s TODO is narrowed, not deleted: macOS is unverified.

## Refactoring Needed

None recorded yet.

## Validation Results

Local, Linux, 2026-12-26, master merged in. No cargo.

- The 18 targets this node enables or re-lists (17 files and the session-activity unit tests): each 20 of 20 with `--runs_per_test=20`.
- Hermetic tests of the eight touched packages and the new part: 216 of 216.
- Workspace-wide guards (git-exec, testing-commons, flat-dependencies and its cuts, placement tests): pass.
- Clippy (`-Dwarnings`) and rustfmt aspects on the touched crates: clean.
- `bazel query 'kind("rust_test", //packages/...)'`: loads, 1798 targets.
- CI script tests under Bun: 415 of 417; the two failures are `vite-prebundle.test.ts`, which needs `node_modules`.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
