# Changeset: Name two in-process suites for what they are, so CI runs them

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 1 — two test files renamed, no code change
**Snapshot mode:** full
**PR**: [#1451](https://github.com/uppin/tddy-coder/pull/1451)
**PR title**: `test(daemon,lsp-executor): name two in-process suites for what they are, so CI runs them (#e2e-rigs 3/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-in-process-names-initial-discovery.md](./2026-12-27-e2e-rigs-in-process-names-initial-discovery.md)

## Summary

#1446 tags a test `e2e` when its file name has the word `e2e`, and CI does not run that tag. These two suites are skipped for their name only. After this change: they carry no `e2e` tag and run with the tests of their crates.

## Responsibility

- `packages/tddy-daemon/tests/relay_e2e_acceptance.rs` → `relay_forwarding_acceptance.rs`; `packages/tddy-lsp-executor/tests/e2e_test.rs` → `shared_server_acceptance.rs`. Both call crate APIs over in-memory fakes and start no program under test, so by the operator rule they are integration tests (IT), not e2e rigs.
- Every reference to the old names.

## Boundaries

- The tests' bodies.
- The tag rule itself (n6).

## Placement

**Streak:** `#e2e-rigs` — n3 of 6
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** it consumes nothing of the other nodes and nothing consumes it

## Dependencies

None.

## Draft PR contract

The first push of this PR, not its deliverable: the two renamed files. Nothing is red: the baseline is green before and after.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes
**Concurrent with:** n1, n2
**Blocks:** nothing

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ⚠ DURING — tests use cheap RPC, LiveKit only for compatibility — [`2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md`](../todo/2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md)

It names `relay_e2e_acceptance`. The wrap corrects the name there.

## Technical Changes

### State A (Current)

#1446 tags a test `e2e` when its file name has the word `e2e`, and CI does not run that tag. These two suites are skipped for their name only.

### State B (Target)

They carry no `e2e` tag and run with the tests of their crates.

## Acceptance Tests

- `packages/tddy-daemon/tests/relay_forwarding_acceptance.rs` — its 4 tests
- `packages/tddy-lsp-executor/tests/shared_server_acceptance.rs` — its 1 test

## Scope

- [x] **Implementation**: the responsibilities above
- [x] **Testing**: every suite named above passes
- [x] **Measured**: nothing to measure, both suites keep their dependencies
- [x] **Package Documentation**: none names the two files

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-in-process-names-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [x] Failing acceptance tests: none, a rename has no red phase; the renamed suites pass before and after
- [x] Run the renamed suites (3 targets pass)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — not applicable
- [x] TDD Green — the renames
- [x] Run the touched suites — 3 of 3 targets pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
