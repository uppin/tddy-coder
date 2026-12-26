# Run the LiveKit suites under Bazel against one shared server - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

All 37 files are `livekit` targets sharing the server `LIVEKIT_TESTKIT_WS_URL` names. A run without that variable fails at once instead of starting 37 containers.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 37 test files need a LiveKit server and are left out of Bazel by an operator decision of 2026-12-23, made while cargo still ran them.

## Proposed Changes

### What's Changing

- the `livekit` capability: `--config=livekit`, its tag and its server environment
- `Rust LiveKit e2e tests` running on Bazel
- `scripts/bazel-livekit.sh`: start or reuse the server, run the set, stop what it started

### What's Staying the Same

- `scripts/livekit-ci-server.sh`'s own behaviour
- replacing LiveKit with an in-process double

## Impact Analysis

### Technical Impact

Today: The files are `excluded`. CI runs `tddy-livekit-compat-tests` and the testkit with nextest against a shared server; the daemon's files start containers of their own.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Add `test:livekit` to `.bazelrc` (forward `LIVEKIT_TESTKIT_WS_URL`, limit parallel jobs as nextest did) and `livekit` to the known capabilities.
2. Write `scripts/bazel-livekit.sh`.
3. Tag the 25 compat files and the testkit's, then the daemon's seven, the lifecycle's two and the worktree-service's two; stage the binaries they start.
4. Carry over nextest's three permanently skipped LiveKit tests by name with their reasons, or fix them.
5. Swap the CI leg, keeping its name and its report.
6. Delete the exclusions and TODO files.

## Acceptance Criteria

- [ ] all 37 files run in CI under Bazel against one server
- [ ] no container is started per test

## References

- Changeset: [2026-12-26-bazel-only-rust-livekit-tests.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-livekit-tests.md)
