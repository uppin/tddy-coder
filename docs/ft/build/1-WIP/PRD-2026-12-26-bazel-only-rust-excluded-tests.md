# Run the last hermetic tests Bazel left out, in seven crates - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

Each of the 17 files is a hermetic target. `excluded` lines remain only for LiveKit, rust-analyzer and VM suites, which other nodes of this streak own.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 17 excluded files and one skipped test need no host capability: they lack a declared binary, a fixture owned by a web package, or a route to the stub git that did not exist when they were left out.

## Proposed Changes

### What's Changing

- the `BUILD.bazel` files that export fixtures from `tddy-web`, `tddy-session-create-web` and `tddy-workqueue-web`
- the 17 files' Bazel targets
- an order-independent assertion in `tddy-session-activity`'s cursor post-tool-use test

### What's Staying the Same

- building any web package with Bazel
- tests that need a host tool, LiveKit, rust-analyzer or qemu

## Impact Analysis

### Technical Impact

Today: The TODO files name each cause. Two git causes are out of date: the stub now has remotes, diffs and merges.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Export the web fixtures from file-only `BUILD.bazel` packages and give them to the three tool-engine files as `test_data`.
2. Run the 12 git files on the stub; fix the helper that bypasses `tddy-git-exec`, or extend the stub where it refuses.
3. Declare the binaries the two sandbox files start.
4. Compare parsed JSON values in the session-activity test and drop the skip.
5. Run each with `--runs_per_test=20` before removing its `excluded` line.
6. Delete the TODO files this closes.

## Acceptance Criteria

- [ ] the 17 files and the skipped test run in the hermetic set

## References

- Changeset: [2026-12-26-bazel-only-rust-excluded-tests.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-excluded-tests.md)
