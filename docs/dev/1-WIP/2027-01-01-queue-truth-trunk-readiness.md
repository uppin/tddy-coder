# Changeset: Trunk state as readiness — master's health, base freshness and trunk commits hold and release items

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several packages, trunk checks read through the inbox, schedule condition change
**Snapshot mode:** full
**Streak:** `#queue-truth` n12/12 — branch `feature/queue-truth/trunk-readiness`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-changeset-format`
- `tddy-work-queue`
- `tddy-daemon-rpc`
- `tddy-daemon`
- `tddy-workqueue-web`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-trunk-readiness.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-trunk-readiness.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-trunk-readiness-initial-discovery.md`](2027-01-01-queue-truth-trunk-readiness-initial-discovery.md)

## Summary

The queue keeps its trunk's state — tip, checks at the tip (green / red / running), red since — from the GitHub inbox (`branch_commits`, `checks_at(tip)`), and each item's freshness against it (behind by N, predicted conflict). Master red adds a `trunk.red` hold (n6's holds surface) to every item with an open PR and a `trunk` condition to armed merges; a trunk commit re-evaluates freshness and marks items that need a propagate. Each change is a `work_queue` activity.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- No trunk check health read anywhere.
- Trunk commits reach orchestrators as `TrunkCommit` records (`trunk_watch`); `CheckBaseFreshness` covers only the orchestrator's home.
- Schedules' merge conditions: order, current, checks, review.

**State B:**

- `WorkQueue.trunk: Option<TrunkState>`; `src/state_sync/trunk_source.rs` over the inbox.
- `trunk.red` hold via n6; `trunk.behind` signal per item.
- Merge condition `trunk` (blocked while red) in `rules/src/schedule.rs`, its fact from the queue state.

## Scope

- [ ] Trunk source.
- [ ] Holds + freshness signals.
- [ ] Schedule condition.
- [ ] Docs.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `TrunkState` | none |
| `packages/tddy-work-queue/src/state_sync/trunk_source.rs` | new | none |
| `packages/tddy-work-queue/rules/src/{readiness_holds.rs, schedule.rs}` | edit — trunk hold, merge condition | none |
| `packages/tddy-work-queue/tests/trunk_readiness_acceptance.rs` | new | none |
| `packages/tddy-daemon-rpc/src/work_queue/schedules/facts.rs` | edit — trunk fact | P126/P128 (row 5), P138/P295 (row 8) |
| `packages/tddy-daemon/src/runtime/queue_state_sync.rs` | edit — inbox to the trunk source | none |
| `packages/tddy-workqueue-web/src/{WorkQueueStatusBar.tsx, SchedulesPanel.tsx}` | edit — trunk state, condition | none |

## Responsibility

- Owns `TrunkState`, the trunk source, `trunk.*` keys and the `trunk` merge condition.

## Boundaries

- Does not rebase or propagate automatically.
- Does not change the trunk watch for orchestrators' homes.

## Placement

**Streak:** `#queue-truth` — n12 of 12
**Unit:** stack `state-sync` — position 10 of 10 (n1 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11 · **n12**)
**Base:** `feature/queue-truth/session-reports` (n11)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n6 (holds surface + behaviour) and n1 (door).

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door | writes `trunk.*` | change the door |
| n6 `readiness-limits` | holds in readiness | adds the `trunk.red` hold kind | change other holds |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `TrunkState`, `TrunkChecks` and `WorkQueue.trunk` (format); `Hold::TrunkRed` and `TRUNK_RED_KEY` (readiness-limits' rule); `schedule::{evaluate_with_trunk, TrunkVerdict, TRUNK_CONDITION}`; the `TrunkReadings` port and `TrunkReading`; `QueueTrunkSync::refresh` — bodies `TODO(trunk-readiness)`; the failing Rust tests. The daemon-rpc schedule fact, the daemon inbox adapter and the web status are green's.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n1 and n6 are green
**Concurrent with:** n11
**Blocks:** none
**Flat-deps gate:** rows 5, 8 for `schedules/facts.rs`. Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_red_trunk_holds_items_with_open_prs_and_is_announced`** — `packages/tddy-work-queue/tests/trunk_readiness_acceptance.rs`
  Inbox checks at tip failed → `trunk.red` holds, activity.
- **`a_green_trunk_releases_the_hold`** — `packages/tddy-work-queue/tests/trunk_readiness_acceptance.rs`
  Checks pass → released.
- **`a_trunk_commit_marks_items_behind_it`** — `packages/tddy-work-queue/tests/trunk_readiness_acceptance.rs`
  New tip → `trunk.behind` N on stack roots.
- **`an_unchanged_trunk_writes_nothing`** — `packages/tddy-work-queue/tests/trunk_readiness_acceptance.rs`
  A repeated reading leaves the queue and the activities as they were.
- **`an_armed_merge_waits_while_the_trunk_is_red`** — `packages/tddy-work-queue/rules/tests/schedule_unit.rs`
  `trunk` condition blocked with detail.

## Green steps

1. Rebase onto n11's tip; n1 and n6 tests pass.
2. Trunk source + model.
3. Hold + freshness signals.
4. Schedule condition + facts (after rows 5, 8).
5. View.
6. Docs.
7. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
8. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The trunk condition is an additive `evaluate_with_trunk`, not a new `ScheduleSnapshot` field.** `ScheduleSnapshot` is built in `tddy-daemon-rpc/src/work_queue/schedules/evaluate.rs`, under flat-deps rows P126/P128, so a new field would break a row-gated file in the contract. Green switches that caller to the new function.
- **`trunk.red` is written by the trunk source itself, on every item with an open PR.** A red trunk holds merges, not starts: an item without a PR isn't held. It reuses readiness-limits' `Hold` surface through `Hold::TrunkRed`, so waves and the status read one list of holds.
- **An unknown trunk (never read) meets the condition.** The queue holds nothing on a fact it doesn't have yet; the first reading decides.
- Trunk red holds items with open PRs only (planning continues).
- Freshness is information, not a hold.
- Risk: rows 5, 8.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-trunk-readiness-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
