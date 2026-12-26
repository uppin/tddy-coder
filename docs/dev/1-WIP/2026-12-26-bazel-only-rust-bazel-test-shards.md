# Changeset: Run the Bazel check as shards with per-test counts, and build what master ships on every pull request

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — a CI workflow, two scripts and a report conversion
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 7/16
**PR:** [#1403](https://github.com/uppin/tddy-coder/pull/1403)

## Initial Discovery

[2026-12-26-bazel-only-rust-bazel-test-shards-initial-discovery.md](./2026-12-26-bazel-only-rust-bazel-test-shards-initial-discovery.md)

## Affected Packages

- No package: CI workflows, root scripts and `docs/dev/guides/`.

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-bazel-test-shards.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-bazel-test-shards.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

Bazel shards chosen from the affected selection, with `Bazel` as their sum. Each converts its logs to JUnit, so `scripts/ci-status.sh` prints counts and failing test names for Bazel too. A job beside the shards builds the affected libraries and binaries with `-c opt`, so code that breaks only in a release build fails the pull request.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. One Bazel runner takes over an hour for a full run and reports one line per target, so a red run does not say which Rust test failed. The check cannot stand in for `Rust tests` until it is as fast and as readable.

## Responsibility

This PR owns:

- `scripts/bazel-shards.ts`: splits a selection into shards that share as few rebuilt crates as possible
- `scripts/bazel-junit.ts`: JUnit from libtest logs, one case per Rust test
- the shard jobs of `bazel.yml` and the `Bazel` check as their sum
- `scripts/bazel-release-check.sh <selection>`: builds the selection's `build` lines with `-c opt`, after proving on a canary that it can see release-only breakage
- `tools/release-canary`: a crate that builds by default and fails with `-c opt`

## Boundaries

This PR does not touch:

- a remote cache: it is an external dependency and needs its own decision
- moving `Rust tests` onto these shards and removing nextest (drop-cargo, once every suite is on Bazel)
- which capability sets the job offers (capability-tests)
- the release profile of master's own jobs (release-build)

## Placement

**Streak:** `#bazel-only-rust` — 7 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `splitIntoShards(lines, count)` in `scripts/bazel-shards.ts`: the signature; body to implement
- `junitOf(logs)` in `scripts/bazel-junit.ts`: the signature; body to implement
- `scripts/bazel-release-check.sh <selection>`: usage, exit statuses; body to implement
- `tools/release-canary`: complete
- `scripts/bazel-run.sh`: complete

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-12-24-bazel-linux-sandbox-gaps.md](../todo/2026-12-24-bazel-linux-sandbox-gaps.md)

Its closing condition is a green full run on Linux; a master run of these shards is that evidence.

### ⚠ DURING — [2026-10-18-rust-tests-that-flaked-once-in-four-ci-attempts-of-651.md](../todo/2026-10-18-rust-tests-that-flaked-once-in-four-ci-attempts-of-651.md)

nextest retried twice; Bazel does not until this node sets it.

## Scope

- [x] Implement the splitter: whole packages, weighed by test-target count, largest first.
- [x] Implement the log converter from recorded `test.log` samples.
- [x] Turn the `Bazel` job into a select job, shard jobs and a sum named `Bazel`; restore the repository cache in each shard, save it from one. Saved from a job of its own, `Bazel cache`.
- [ ] Publish the reports and check `scripts/ci-status.sh` reads them. — published per shard; that `ci-status.sh` prints them is read from the script only, to be seen on the first CI run
- [ ] Measure a full run and set the shard count from it; write the numbers in `ci.md`. — not measured: needs the first full CI run; 4 shards until then
- [x] Set `--flaky_test_attempts` to what nextest allowed and report flakes.
- [x] Implement the release check: the canary first, in both configurations, then the `build` lines in one `-c opt` call.
- [ ] Add its job to `bazel.yml` beside the shards, on the same selection, and make `Bazel` need it. Measure it and write the time in `ci.md`. — job added and needed by `Bazel`; not measured yet
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

One 300-minute `Bazel` job; full runs took 62 to 75 minutes on 2026-12-26. Bazel's `test.xml` holds one case per target. The cargo jobs get their counts from nextest's JUnit through `action-junit-report`. The check builds the default configuration only, while master ships `-c opt`: #1323 broke master's release build after every PR check had passed.

### State B (Target)

Bazel shards chosen from the affected selection, with `Bazel` as their sum. Each converts its logs to JUnit, so `scripts/ci-status.sh` prints counts and failing test names for Bazel too. A job beside the shards builds the affected libraries and binaries with `-c opt`, so code that breaks only in a release build fails the pull request.

### Delta (What's Changing)

- No package: CI workflows, root scripts and `docs/dev/guides/`.
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Implement the splitter: whole packages, weighed by test-target count, largest first.
2. [x] Implement the log converter from recorded `test.log` samples.
3. [x] Turn the `Bazel` job into a select job, shard jobs and a sum named `Bazel`; restore the repository cache in each shard, save it from one. Saved from a job of its own, `Bazel cache`.
4. [ ] Publish the reports and check `scripts/ci-status.sh` reads them. — published per shard; that `ci-status.sh` prints them is read from the script only, to be seen on the first CI run
5. [ ] Measure a full run and set the shard count from it; write the numbers in `ci.md`. — not measured: needs the first full CI run; 4 shards until then
6. [x] Set `--flaky_test_attempts` to what nextest allowed and report flakes.
7. [x] Implement the release check: the canary first, in both configurations, then the `build` lines in one `-c opt` call.
8. [ ] Add its job to `bazel.yml` beside the shards, on the same selection, and make `Bazel` need it. Measure it and write the time in `ci.md`. — job added and needed by `Bazel`; not measured yet

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-junit.test.ts`
  - line 15: has one case per Rust test, under its target
  - line 37: a failed test carries its own output
  - line 63: an ignored test is reported as skipped
  - line 78: a target that died before its summary is a failure, not a target without tests
  - line 89: escapes what XML cannot hold
- `scripts/bazel-release-check.test.ts`
  - line 57: builds the selected libraries and binaries together, as master ships them
  - line 71: leaves the tests of the selection out
  - line 93: a target that breaks only in a release build fails the run
  - line 104: a release build that accepts the canary fails the run, names it, and builds nothing else
  - line 117: a canary that builds in no configuration proves nothing, so it fails the run
  - line 130: a selection with only tests builds nothing for release and passes
  - line 144: cannot pass on a pull request whose release build failed
- `scripts/bazel-shards-ci.test.ts`
  - line 28: runs its selection in several shards and lets each finish
  - line 38: passes only when every shard succeeded, also when one was cancelled
  - line 51: publishes a per-test report from every shard
  - line 61: saves the Bazel cache from one place
- `scripts/bazel-shards.test.ts`
  - line 15: puts every line in exactly one shard
  - line 27: keeps a package's targets together
  - line 39: deals the heaviest package first, to the shard with the fewest tests
  - line 55: splits one selection the same way whatever order it arrives in
  - line 67: leaves shards empty when there are fewer packages than shards
  - line 78: keeps a non-hermetic test's capability with its label


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- `Rust tests` stays on nextest in this node: 150 test files do not run under Bazel until four other nodes land, and a required check must not lose coverage in between.
- **The release-configuration check lives here** (operator scope, 2026-12-26) because this PR owns the jobs of the `Bazel` check. It is a job of its own, so it adds runner time and not waiting time unless it is slower than the slowest shard.
- It builds libraries and binaries, not tests: tests ship nowhere, and building them twice would double the longest job.
- `-c opt` is what 1/16 release-build stages for a release; both PRs pin that flag in a test. The check runs on x86_64, so code that breaks only in a release build for arm64 is still first seen by master.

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
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass — no package is touched; the Bazel script tests pass (155)
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
