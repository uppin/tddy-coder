# Changeset: Run the LiveKit suites under Bazel against one shared server

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — five crates, a real server, a CI check to swap
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 13/16
**PR:** [#1410](https://github.com/uppin/tddy-coder/pull/1410)

## Initial Discovery

[2026-12-26-bazel-only-rust-livekit-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-livekit-tests-initial-discovery.md)

## Affected Packages

- **tddy-livekit-compat-tests** (`packages/tddy-livekit-compat-tests`): 25 files run
- **tddy-daemon** (`packages/tddy-daemon`): 7 files run
- **tddy-livekit-testkit** (`packages/tddy-livekit-testkit`): 1 file runs
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): 2 files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 2 files run

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-livekit-tests.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-livekit-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

All 37 files are `livekit` targets sharing the server `LIVEKIT_TESTKIT_WS_URL` names. A run without that variable fails at once instead of starting 37 containers.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 37 test files need a LiveKit server and are left out of Bazel by an operator decision of 2026-12-23, made while cargo still ran them.

## Responsibility

This PR owns:

- the `livekit` capability: `--config=livekit`, its tag and its server environment
- `Rust LiveKit e2e tests` running on Bazel
- `scripts/bazel-livekit.sh`: start or reuse the server, run the set, stop what it started

## Boundaries

This PR does not touch:

- `scripts/livekit-ci-server.sh`'s own behaviour
- replacing LiveKit with an in-process double

## Placement

**Streak:** `#bazel-only-rust` — 13 of 16
**Unit:** stack `capability-tests` — position 2 of 2 (2/16 · **13/16**)
**Base:** `feature/bazel-only-rust/capability-tests`
**Snapshot mode:** full — the worktree builds Rust
**Why stacked:** capability-tests: `--capabilities livekit` is one more set.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 2/16 capability-tests (#1399) | capability sets that run by tag, per-file tags | `--capabilities livekit` is one more set (behaviour) | change the runner or the macro |

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-livekit.sh [<label>…]`: usage, exit statuses; body to implement

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — it needs 2/16 capability-tests (#1399) to deliver capability sets that run by tag, per-file tags
**Concurrent with:** 11/16 dev-scripts (#1408), 12/16 snapshot-packages (#1409), 14/16 desktop-bundle (#1411)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-livekit-compat-tests.md](../todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md)

All 25 files run.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-livekit-testkit.md](../todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md)

The file runs.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-daemon.md](../todo/2026-12-22-bazel-tests-tddy-daemon.md)

All seven files run.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-worktree-service.md](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md)

The last two files run.

### ⚠ DURING — [2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md](../todo/2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md)

The shared-server half is what this node does for Bazel; the deadline waits stay open.

## Scope

- [ ] Add `test:livekit` to `.bazelrc` (forward `LIVEKIT_TESTKIT_WS_URL`, limit parallel jobs as nextest did) and `livekit` to the known capabilities.
- [ ] Write `scripts/bazel-livekit.sh`.
- [ ] Tag the 25 compat files and the testkit's, then the daemon's seven, the lifecycle's two and the worktree-service's two; stage the binaries they start.
- [ ] Carry over nextest's three permanently skipped LiveKit tests by name with their reasons, or fix them.
- [ ] Swap the CI leg, keeping its name and its report.
- [ ] Delete the exclusions and TODO files.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

The files are `excluded`. CI runs `tddy-livekit-compat-tests` and the testkit with nextest against a shared server; the daemon's files start containers of their own.

### State B (Target)

All 37 files are `livekit` targets sharing the server `LIVEKIT_TESTKIT_WS_URL` names. A run without that variable fails at once instead of starting 37 containers.

### Delta (What's Changing)

- **tddy-livekit-compat-tests** (`packages/tddy-livekit-compat-tests`): 25 files run
- **tddy-daemon** (`packages/tddy-daemon`): 7 files run
- **tddy-livekit-testkit** (`packages/tddy-livekit-testkit`): 1 file runs
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): 2 files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 2 files run
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Add `test:livekit` to `.bazelrc` (forward `LIVEKIT_TESTKIT_WS_URL`, limit parallel jobs as nextest did) and `livekit` to the known capabilities.
2. [ ] Write `scripts/bazel-livekit.sh`.
3. [ ] Tag the 25 compat files and the testkit's, then the daemon's seven, the lifecycle's two and the worktree-service's two; stage the binaries they start.
4. [ ] Carry over nextest's three permanently skipped LiveKit tests by name with their reasons, or fix them.
5. [ ] Swap the CI leg, keeping its name and its report.
6. [ ] Delete the exclusions and TODO files.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-livekit.test.ts`
  - line 39: uses a running server and leaves it running
  - line 59: starts a server when none is named, and stops it afterwards
  - line 76: stops the server it started when a test fails, and returns the failure
  - line 91: are not left out of Bazel
  - line 105: are all 37 of them `livekit` tests
  - line 115: runs scripts/bazel-livekit.sh and no cargo


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- This reverses the 2026-12-23 exclusion because its reason, that cargo still runs them, ends with this streak.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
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
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
