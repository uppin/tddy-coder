# Changeset: Run the Bazel check as shards with per-test counts

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — a CI workflow, two scripts and a report conversion
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 7/16

## Initial Discovery

[2026-12-26-bazel-only-rust-bazel-test-shards-initial-discovery.md](./2026-12-26-bazel-only-rust-bazel-test-shards-initial-discovery.md)

## Affected Packages

- No package: CI workflows, root scripts and `docs/dev/guides/`.

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-bazel-test-shards.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-bazel-test-shards.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

Bazel shards chosen from the affected selection, with `Bazel` as their sum. Each converts its logs to JUnit, so `scripts/ci-status.sh` prints counts and failing test names for Bazel too.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. One Bazel runner takes over an hour for a full run and reports one line per target, so a red run does not say which Rust test failed. The check cannot stand in for `Rust tests` until it is as fast and as readable.

## Responsibility

This PR owns:

- `scripts/bazel-shards.ts`: splits a selection into shards that share as few rebuilt crates as possible
- `scripts/bazel-junit.ts`: JUnit from libtest logs, one case per Rust test
- the shard jobs of `bazel.yml` and the `Bazel` check as their sum

## Boundaries

This PR does not touch:

- a remote cache: it is an external dependency and needs its own decision
- moving `Rust tests` onto these shards and removing nextest (drop-cargo, once every suite is on Bazel)
- which capability sets the job offers (capability-tests)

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

- `scripts/bazel-shards.ts`: splits a selection into shards that share as few rebuilt crates as possible
- `scripts/bazel-junit.ts`: JUnit from libtest logs, one case per Rust test
- the shard jobs of `bazel.yml` and the `Bazel` check as their sum

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests, 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 8/16 restructure-bazel, 9/16 coverage-bazel, 10/16 vm-tests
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

- [ ] Implement the splitter: whole packages, weighed by test-target count, largest first.
- [ ] Implement the log converter from recorded `test.log` samples.
- [ ] Turn the `Bazel` job into a select job, shard jobs and a sum named `Bazel`; restore the repository cache in each shard, save it from one.
- [ ] Publish the reports and check `scripts/ci-status.sh` reads them.
- [ ] Measure a full run and set the shard count from it; write the numbers in `ci.md`.
- [ ] Set `--flaky_test_attempts` to what nextest allowed and report flakes.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

One 300-minute `Bazel` job; full runs took 62 to 75 minutes on 2026-12-26. Bazel's `test.xml` holds one case per target. The cargo jobs get their counts from nextest's JUnit through `action-junit-report`.

### State B (Target)

Bazel shards chosen from the affected selection, with `Bazel` as their sum. Each converts its logs to JUnit, so `scripts/ci-status.sh` prints counts and failing test names for Bazel too.

### Delta (What's Changing)

- No package: CI workflows, root scripts and `docs/dev/guides/`.
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Implement the splitter: whole packages, weighed by test-target count, largest first.
2. [ ] Implement the log converter from recorded `test.log` samples.
3. [ ] Turn the `Bazel` job into a select job, shard jobs and a sum named `Bazel`; restore the repository cache in each shard, save it from one.
4. [ ] Publish the reports and check `scripts/ci-status.sh` reads them.
5. [ ] Measure a full run and set the shard count from it; write the numbers in `ci.md`.
6. [ ] Set `--flaky_test_attempts` to what nextest allowed and report flakes.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

`scripts/bazel-shards.test.ts`

- every test lands in exactly one shard
- tests of one package stay together
- shards are balanced by weight
- the same selection always splits the same way
- fewer packages than shards leaves the rest empty, and an empty shard passes

`scripts/bazel-junit.test.ts`

- each Rust test in a log is one JUnit case under its target
- a failed test carries its own output
- an ignored test is reported as skipped
- a target that died before its summary is a failure, not zero tests
- XML special characters in output are escaped

`scripts/bazel-shards-ci.test.ts`

- the Bazel check is the sum of its shards
- a cancelled shard fails the sum
- every shard publishes a per-test report
- only one job saves the Bazel cache

## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- `Rust tests` stays on nextest in this node: 150 test files do not run under Bazel until four other nodes land, and a required check must not lose coverage in between.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
