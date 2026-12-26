# Run the Bazel check as shards with per-test counts - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

Bazel shards chosen from the affected selection, with `Bazel` as their sum. Each converts its logs to JUnit, so `scripts/ci-status.sh` prints counts and failing test names for Bazel too.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. One Bazel runner takes over an hour for a full run and reports one line per target, so a red run does not say which Rust test failed. The check cannot stand in for `Rust tests` until it is as fast and as readable.

## Proposed Changes

### What's Changing

- `scripts/bazel-shards.ts`: splits a selection into shards that share as few rebuilt crates as possible
- `scripts/bazel-junit.ts`: JUnit from libtest logs, one case per Rust test
- the shard jobs of `bazel.yml` and the `Bazel` check as their sum

### What's Staying the Same

- a remote cache: it is an external dependency and needs its own decision
- moving `Rust tests` onto these shards and removing nextest (drop-cargo, once every suite is on Bazel)
- which capability sets the job offers (capability-tests)

## Impact Analysis

### Technical Impact

Today: One 300-minute `Bazel` job; full runs took 62 to 75 minutes on 2026-12-26. Bazel's `test.xml` holds one case per target. The cargo jobs get their counts from nextest's JUnit through `action-junit-report`.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement the splitter: whole packages, weighed by test-target count, largest first.
2. Implement the log converter from recorded `test.log` samples.
3. Turn the `Bazel` job into a select job, shard jobs and a sum named `Bazel`; restore the repository cache in each shard, save it from one.
4. Publish the reports and check `scripts/ci-status.sh` reads them.
5. Measure a full run and set the shard count from it; write the numbers in `ci.md`.
6. Set `--flaky_test_attempts` to what nextest allowed and report flakes.

## Acceptance Criteria

- [ ] a pull request that touches one crate reports its test count from Bazel
- [ ] a failing Rust test is named in `scripts/ci-status.sh --failures`
- [ ] `Bazel` cannot pass while a shard failed or was cancelled

## References

- Changeset: [2026-12-26-bazel-only-rust-bazel-test-shards.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-bazel-test-shards.md)
