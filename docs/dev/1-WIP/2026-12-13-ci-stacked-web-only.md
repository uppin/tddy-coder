# Changeset: Cumulative classification for stacked web-only PRs (#snapshot-only 2/3)

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**PR**: [#1232](https://github.com/uppin/tddy-coder/pull/1232)
**Type**: Bug Fix
**Complexity**: 2 — one script, one workflow, pinned by existing test files
**Snapshot mode:** full

## Initial Discovery

[2026-12-13-ci-stacked-web-only-initial-discovery.md](./2026-12-13-ci-stacked-web-only-initial-discovery.md)

## Affected Packages

- **scripts + CI**: `scripts/ci-web-only.ts`, `.github/workflows/build-gate.yml`, tests
  `scripts/ci-web-only-stacked.test.ts`. Docs at wrap: `docs/dev/guides/ci.md` § Web-only PRs.

## Related Feature Documentation

- [2026-12-13-ci-stacked-web-only-prd.md](./2026-12-13-ci-stacked-web-only-prd.md)
- PR #1228 — the classification this fixes

## Summary

The build gate classifies a PR from its cumulative changed-file list: every file changed between
the merge-base with `master` and the PR head. A Rust path anywhere in a stack therefore forces
`full`; a stack that is web-only all the way down keeps the fast path.

## Scope

- [x] `scripts/ci-web-only.ts` resolves the classification base as the merge-base with `master`
- [x] `build-gate.yml` passes the master ref and checks out enough history for the merge-base
- [x] Tests pin stacked-Rust → `full`, stacked-web → `web-only`, ordinary PR unchanged
- [ ] `docs/dev/guides/ci.md` § Web-only and docs-only PRs states the cumulative rule at wrap

## Responsibility

This PR owns the classification-base change in `scripts/ci-web-only.ts` and `build-gate.yml` and
its tests. It owns no local snapshot machinery (n1) and no guidance (n2).

## Boundaries

No change to the allowlist itself, no staging of parent-PR artifacts, no change to what a
`web-only` run does once classified. Stacked PRs that are not web-only are untouched.

## Placement

**Streak:** `#snapshot-only` — n3 of 3, label 2/3
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None.

## Draft PR contract

Publish `classificationFiles(...)` in `scripts/ci-web-only.ts` (signature only) plus
`scripts/ci-web-only-stacked.test.ts` failing against it and against the current `build-gate.yml`.
The fix lands in the same PR; it never merges in this state.

Published surface:

- `classificationFiles(changedFilesBetween, mergeBaseBetween, masterRef, head): string[]` —
  the files changed between `mergeBaseBetween(masterRef, head)` and `head`.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes
**Concurrent with:** n1
**Blocks:** nothing

## Technical Changes

### State A (Current)

`build-gate.yml` passes the PR's base SHA; `ci-web-only.ts` diffs `base...head`. A frontend-only PR
stacked on a Rust PR classifies `web-only` and tests against master snapshot binaries that lack
the parent's Rust changes.

### State B (Target)

The gate diffs from the merge-base with `master`; the whole stack's changes decide the mode.

### Delta

- `scripts/ci-web-only.ts`: `classificationFiles` + CLI wiring (`--master` ref)
- `.github/workflows/build-gate.yml`: pass the master ref; fetch depth covers the merge-base
- `scripts/ci-web-only-stacked.test.ts` (new)

## Implementation Milestones

- [x] M1: `classificationFiles` green; CLI classifies stacked fixtures correctly
- [x] M2: `build-gate.yml` passes the master ref; workflow pin test green
- [x] M3: existing `ci-web-only` suites still green (ordinary PRs unchanged)

## Testing Plan

**Primary:** bun tests. Unit: injected diff/merge-base functions (no git needed). Workflow pin:
read `build-gate.yml` as text, as `scripts/ci-web-only-ci.test.ts` already does. Scoped:
`./dev bun test ./scripts/ci-web-only-stacked.test.ts ./scripts/ci-web-only.test.ts ./scripts/ci-web-only-ci.test.ts`.

## Acceptance Tests

### scripts

- [x] Cumulative files for a stacked PR include the parent PR's Rust path, so the mode is `full`
- [x] Cumulative files for an all-web stack classify `web-only`
- [x] `build-gate.yml` asks the classifier for the cumulative (merge-base) diff

## Decisions & Trade-offs

- Q10/Q11 are the operator's (2026-12-13, option A each): standalone node, cumulative diff,
  fail-closed. Staging a parent PR's CI artifacts was considered and not chosen.

## TODO

- [x] Record initial discovery (`2026-12-13-ci-stacked-web-only-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b — nothing relevant)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved, 4 tests)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./dev bun test ./scripts/ci-web-only-stacked.test.ts`) — verify pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (workflow/TS only)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
