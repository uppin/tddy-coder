# Changeset: a busy QueryBranch lane slows the PR-Stack view down instead of keeping it at full rate

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one Rust crate and one web package; polling cadence semantics; Cypress component coverage
**Streak**: `#bounds` 6/14 — `feature/bounds/querybranch-pacing`

## Initial Discovery

[2026-12-04-bounds-querybranch-pacing-initial-discovery.md](./2026-12-04-bounds-querybranch-pacing-initial-discovery.md) — Exploration 3 § Gap 6 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md](../todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md) | **⚠ DURING — recorded, not fixed here** (operator, 2026-12-04: pacing only). Batching, server cache, push stay open; its "cache the PR status" bullet is largely answered already by the GitHub inbox — note that in the entry at wrap. |
| `packages/tddy-daemon-rpc/docs/code-issues/` | Not analysed (no directory). |

## Affected Packages

- **tddy-daemon-rpc**: `src/work_queue/branch_reads.rs` (refused legs propagate)
- **tddy-workqueue-web**: `src/useQueryBranch.ts`, `src/queryBranchPacing.ts`

## Related Feature Documentation

- PRD: [docs/ft/web/1-WIP/PRD-2026-12-04-bounds-querybranch-pacing.md](../../ft/web/1-WIP/PRD-2026-12-04-bounds-querybranch-pacing.md)
- [docs/ft/web/prstack-package.md](../../ft/web/prstack-package.md)
- [docs/ft/coder/pr-stack-live-status.md](../../ft/coder/pr-stack-live-status.md)

## Summary

Daemon: a refused worktree or remote leg fails the whole QueryBranch `Unavailable`, like the session leg
already does. Web: a refused/failed query keeps the row's previous resolution and counts as unchanged; a
round with any refusal advances the backoff a step; at most `QUERY_BRANCH_MAX_IN_FLIGHT = 4` queries run at
once.

## Background

6.2k refusals (2026-12-04). Parallel per-branch queries exceed the 4 permits; `null`s and degraded defaults
enter the fingerprint and reset `unchangedPolls`, so a busy stack stays at 5 s; degraded legs show fake
"no worktree".

## Responsibility

- Leg propagation in `branch_reads.rs`.
- `QUERY_BRANCH_MAX_IN_FLIGHT`, refusal-aware fingerprint and step rule in the web poller.

## Boundaries

- No lane-size change, no batching, no visibility metric (n1 makes the lane visible).

## Placement

**Streak:** `#bounds` — n6 of 14
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None — standalone. Nothing in this PR is another node's surface.

## Draft PR contract

First push: the constant and the pacing helpers' new signatures (`// TODO(querybranch-pacing)`), and the
failing Rust, unit and Cypress tests.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — daemon tests use the lane's own unit harness; web tests use the in-memory RPC backend.
**Concurrent with:** n1, n2, n3, n4, n5, n7
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Daemon legs propagate refusal
- [ ] Web fingerprint + step + in-flight cap

## Technical Changes

### State A

- `branch_reads.rs:50` session leg `?`; `:130-153` worktree, `:162-194` remote swallow refusal → `Default`.
- `useQueryBranch.ts:60-178` `Promise.all` per round (`:136`); `catch { return null }` (`:151-154`); fingerprint (`:131-134,158-160`).
- `queryBranchPacing.ts` 5 s → 15/30/60 s after 3/6/12 unchanged rounds; `createPoller` pauses hidden.

### State B

- Refusals never produce fake values and never reset the backoff; ≤ 4 in flight.

### Delta

- Rust: `branch_reads.rs`, `tests/query_branch_resolution_acceptance.rs` additions.
- Web: `useQueryBranch.ts`, `queryBranchPacing.ts`, `queryBranchPacing.test.ts`, `branchQueries.test.ts`, Cypress `PrStackPollThrottleAcceptance.cy.tsx` additions (in `tddy-session-web/cypress/component/`).

## Implementation Milestones

- [ ] Daemon
- [ ] Web pacing + unit tests
- [ ] Cypress

## Testing Plan

Rust acceptance over a saturated lane; bun unit tests for the pacing helpers; Cypress component test with
`mountWithRpc` + `anInMemoryRpcBackend` returning `Unavailable` for some branches, `cy.tick` for cadence.

## Acceptance Tests

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/tests/query_branch_resolution_acceptance.rs`
- `a_refused_worktree_leg_fails_the_query_instead_of_reporting_no_worktree`
- `a_refused_remote_leg_fails_the_query_instead_of_reporting_no_remote`

**tddy-workqueue-web** — `packages/tddy-workqueue-web/src/queryBranchPacing.test.ts`
- `rounds_that_differ_only_by_refusals_count_as_unchanged`
- `a_round_with_a_refusal_advances_the_backoff_a_step`
- `a_round_never_starts_more_than_four_queries_at_once`

**tddy-session-web** — `packages/tddy-session-web/cypress/component/PrStackPollThrottleAcceptance.cy.tsx`
- `a stack whose lane keeps refusing slows down to the next cadence step`
- `a row whose query was refused keeps showing its previous worktree`

## Technical Debt & Production Readiness

_(populated during development)_

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Pacing only** (operator, 2026-12-04).

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-querybranch-pacing-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-rpc`, `./test -p tddy-workqueue-web`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-rpc -- -D warnings`, `cargo fmt --all --check`, the web package's lint)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
