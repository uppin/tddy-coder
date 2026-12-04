# Changeset: a busy QueryBranch lane slows the PR-Stack view down instead of keeping it at full rate

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one Rust crate and one web package; polling cadence semantics; Cypress component coverage
**Streak**: `#bounds` 5/13 — `feature/bounds/querybranch-pacing`
**PR**: #1137 — https://github.com/uppin/tddy-coder/pull/1137
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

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

- `degrade_unless_refused` in `packages/tddy-daemon-rpc/src/work_queue/branch_reads.rs` and the worktree/remote legs routed through it (they now return `Result`).
- In `packages/tddy-workqueue-web/src/queryBranchPacing.ts`: `QUERY_BRANCH_MAX_IN_FLIGHT`, `RoundAnswer`, `PollPace`, `FIRST_POLL_PACE`, `paceAfterRound`, `mapInFlightCapped`; their use in `useQueryBranch.ts`.

## Boundaries

- No lane-size change, no batching, no visibility metric (n1 makes the lane visible).

## Placement

**Streak:** `#bounds` — n5 of 13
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
**Concurrent with:** n1, n2, n3, n4, n6
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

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

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(querybranch-pacing)` bodies; do
not rename or re-shape the surface. Rust: build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. Web: install with `./dev bun run
local-registry-install` (never plain `bun install`).

1. **`degrade_unless_refused`** — `packages/tddy-daemon-rpc/src/work_queue/branch_reads.rs`. If
   `answered` is `Err(status)` and `status.code() == Code::Unavailable` → return `Err(status)` (log at
   `debug`, the lane already warned). Any other `Err` → `warn!` and `Ok(T::default())`. `Ok(v)` → `Ok(v)`.
   The legs already call it and `query_branch_rpc` already propagates with `?`.
   → `./dev cargo test -p tddy-daemon-rpc --lib branch_reads_unit_tests`
2. **`paceAfterRound`** — `packages/tddy-workqueue-web/src/queryBranchPacing.ts`. Build the new `slots` by
   position: an `answered` entry takes its `fingerprint`; `refused` and `failed` take
   `previous.slots[i]` (the branch keeps its last answer). `changed` = some answered slot differs from
   `previous.slots[i]`. `refusedAny` = some entry is `refused`. `unchangedPolls` = `refusedAny || !changed
   ? previous.unchangedPolls + 1 : 0`.
3. **`mapInFlightCapped`** — same file. A small worker pool: start `min(limit, items.length)` workers;
   each takes the next index from a shared counter, awaits `run(items[i])`, stores the answer at `i`,
   repeats until the items run out; `await Promise.all(workers)`; return the answers array. A rejected
   `run` rejects the whole call (the hook's per-query `try/catch` already turns failures into values).
   → `./dev bun test packages/tddy-workqueue-web/src/queryBranchPacing.test.ts`
4. **Wire the hook** — `packages/tddy-workqueue-web/src/useQueryBranch.ts`. In `poll`: replace
   `Promise.all(activeQueries.map(...))` with `mapInFlightCapped(activeQueries, QUERY_BRANCH_MAX_IN_FLIGHT,
   ...)`; have each query return a `RoundAnswer` — `answered` with `fingerprint(resolution)` (keep the
   existing bigint-safe `JSON.stringify`), `refused` when the caught error is a `ConnectError` with `code
   === Code.Unavailable` (from `@connectrpc/connect`), `failed` otherwise. Replace `previousFingerprint` /
   `unchangedPolls` with one `let pace = FIRST_POLL_PACE`, updated by `paceAfterRound`, and return
   `pace.unchangedPolls`. Keep the ticket ordering and the "leave the previous value" behaviour.
5. **Gates** — `./dev bun test packages/tddy-workqueue-web/src`; the component spec
   `PrStackPollThrottleAcceptance.cy.tsx` (needs unsandboxed Bash for Cypress); `./test -p
   tddy-daemon-rpc`; `./dev cargo clippy --no-deps -p tddy-daemon-rpc --all-targets -- -D warnings`.

Do **not**: change the lane size (`QUERY_BRANCH_PERMITS`), its coalescing, the pacing steps in
`nextQueryBranchDelayMs`, or add a batched RPC (that stays in
`docs/dev/todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md`). The lane's limit/metrics are
n1's (#1131).

## Implementation Milestones

- [ ] Daemon
- [ ] Web pacing + unit tests
- [ ] Cypress

## Testing Plan

Rust unit tests on the pure `degrade_unless_refused` (a lane refusal is a `Status`, so no handler or
saturated lane is needed); bun unit tests on the pure pacing helpers. Component wiring stays covered by the
existing Cypress `PrStackPollThrottleAcceptance.cy.tsx`, which must stay green (pass-2 revision, approved:
no new Cypress spec).

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/src/work_queue/branch_reads_unit_tests.rs`
- `a_refused_worktree_leg_fails_the_query_instead_of_reporting_no_worktree` — ❌
- `a_refused_remote_leg_fails_the_query_instead_of_reporting_no_remote` — ❌
- `a_timed_out_leg_still_degrades_to_its_empty_value` — ✅ regression guard

**tddy-workqueue-web** — `packages/tddy-workqueue-web/src/queryBranchPacing.test.ts` (appended to the existing 4 tests)
- `paceAfterRound › counts rounds that differ only by which branches were refused as unchanged` — ❌
- `paceAfterRound › advances the backoff for a round with a refusal even when another branch changed` — ❌
- `paceAfterRound › resets the backoff when a branch changes and nothing was refused` — ✅ regression guard
- `mapInFlightCapped › never has more than four QueryBranch calls in flight for a ten-branch stack` — ❌

Regression gate: `packages/tddy-session-web/cypress/component/PrStackPollThrottleAcceptance.cy.tsx`.

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) the Rust behaviour is a pure helper (`degrade_unless_refused`) the legs route
  through, unit-tested without a saturated lane; (2) the web behaviour is specified as pure helpers with bun
  tests instead of two new Cypress specs — the existing `PrStackPollThrottleAcceptance.cy.tsx` remains the
  component gate (operator-approved). Still standalone; no overlap with n1's `blocking_lane.rs` edits.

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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
