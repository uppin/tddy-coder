# Changeset: Pull-request changes become item changes — state, checks, review and mergeability synced onto the item

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several packages, an inbox subscription lifecycle following assignment, retiring a published event kind for queue PRs
**Snapshot mode:** full
**Streak:** `#queue-truth` n7/12 — branch `feature/queue-truth/pr-state`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-work-queue` (+ `rules`)
- `tddy-daemon-rpc`
- `tddy-daemon`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-pr-state.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-pr-state.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-pr-state-initial-discovery.md`](2027-01-01-queue-truth-pr-state-initial-discovery.md)

## Summary

The queue subscribes to the GitHub inbox for the PRs its items carry (subscription follows assignment) and syncs each PR's state — open/draft/merged/closed, checks (running/failed/passed with failing names), review decision, mergeability, head SHA — into `pr.*` signals and `WorkItem.pr_status` through n1's door. The orchestrator hears a `work_queue` activity per change instead of a separate `github_pr` record; the daemon stops subscribing queue owners to the `PrWatcher`.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- `PrWatcher` (`tddy-session-activity/src/pr_activity.rs`) publishes `GithubPr` activity per change to the queue owner's session; subscription synced from assignment twice (`daemon-rpc/src/work_queue/links.rs:174-220`, `exec_tool/work_queue_tools/pr_watch_sync.rs`).
- `StreamWorkQueueStatus` reads PR/checks live for the view but stores nothing.

**State B:**

- `src/state_sync/pr_source.rs` keeps one inbox subscription per queue repository and diffs each assigned PR's snapshot (reusing `pr_activity/changes.rs`'s rules moved into `tddy-work-queue/rules` or re-expressed there) into `pr.state`, `pr.checks`, `pr.review`, `pr.mergeable` signals.
- Assignment hooks start and stop the queue's own subscription; the `PrWatcher` sync calls are removed from the two assignment paths.
- A merged PR sets `pr_status` merged (readiness already treats it as met).

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and code issues this change runs into.

### ⚠ DURING — GitHub inbox reads a repository with one project's credential — [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md)

The queue's subscription reads through the same per-repository reader; not made worse (same reads the status stream does). Recorded, not fixed.

## Scope

- [x] PR source + diff rules.
- [x] Subscription follows assignment.
- [x] Remove owner `PrWatcher` subscriptions.
- [ ] Docs: `session-notifications.md` § The pull-request watch narrowed; `pr-stacking.md` § PR state on the item.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-work-queue/rules/src/pr_changes.rs` | new — snapshot diff → signal writes, `assigned_prs`, `repo_of_pr_url` | none |
| `packages/tddy-work-queue/rules/tests/pr_changes_unit.rs` | new | none |
| `packages/tddy-work-queue/src/state_sync/pr_source.rs` | new — `QueuePrSync` | none |
| `packages/tddy-work-queue/api/state_sync.rs` | edit — `PrSnapshots`, `QueuePrAssignments`, `QueuePrSyncs` | none |
| `packages/tddy-work-queue/tests/pr_state_acceptance.rs` | new | none |
| `packages/tddy-session-lifecycle/src/connection_service/svc_queue_pr_wiring.rs` | new — the host's inbox as the queue's `PrSnapshots` | none |
| `packages/tddy-session-lifecycle/src/connection_service/svc_pr_watch_wiring.rs` | edit — `read_pr_rows` shared with the queue's snapshots | none |
| `packages/tddy-session-lifecycle/src/connection_service/svc_trunk_watch_wiring.rs` | edit — `TrunkWatching::inbox_reads` | none |
| `packages/tddy-daemon/src/runtime/queue_pr.rs` (+ `queue_pr/tests.rs`) | new — `QueuePrHost`: per-user sync, one subscription per repository, event-driven | none |
| `packages/tddy-daemon/src/runtime/queue_sync.rs`, `mount.rs`, `runtime.rs` | edit — `local_queue_door`; attach, spawn and re-arm | none |
| `packages/tddy-daemon-rpc/src/work_queue/links.rs` | edit — assignment edits reconcile the queue's PR sync; startup re-arm; `sync_queue_pr_watches` removed | P126/P128 (row 5), P138/P295 (row 8), P146 (late) |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/{pr_sync.rs, stack_tools.rs}`, `work_queue_tools.rs` | new `pr_sync.rs` replaces `pr_watch_sync.rs` (removed) | P126/P128, P151 (row 6) |
| `packages/tddy-daemon-rpc/src/{exec_tool.rs, work_queue.rs, families.rs}` | edit — the late-bound `queue_pr_syncs` cell replaces `pr_watcher`; `attach_queue_pr_syncs`, `start_queue_pr_syncs` | none |
| `packages/tddy-daemon-rpc/tests/work_item_links_rpc_acceptance.rs` | edit — the unassign hook test | none |
| `packages/tddy-session-activity/docs/session-notifications.md`, `docs/ft/coder/pr-stacking.md` | doc delta via changeset | n/a |

## Responsibility

- Owns `pr.*` signal keys, the queue's PR source and its subscription lifecycle.
- Owns retiring owner `PrWatcher` subscriptions for queue-assigned PRs.

## Boundaries

- Does not delete `PrWatcher`, the `github_pr` watch kind or `svc_pr_watch_wiring.rs` (late row P303 touches the wiring) — TODO recorded.
- Does not open PRs (n3) or merge (n2).
- Does not change `StreamWorkQueueStatus`.

## Placement

**Streak:** `#queue-truth` — n7 of 12
**Unit:** stack `state-sync` — position 5 of 10 (n1 · n4 · n5 · n6 · **n7** · n8 · n9 · n10 · n11 · n12)
**Base:** `feature/queue-truth/readiness-limits` (n6)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1: every change is written through n1's door.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door, `ItemSignal` | writes `pr.*` | change the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_work_queue_rules::pr_changes::{PrSnapshot, PrState, PrChecks, pr_signals, cleared_pr_signals, PR_*_KEY}`; the `PrSnapshots` port; `QueuePrSync` (`assigned`, `unassigned`, `on_pr_changed`, `repositories`) — bodies `TODO(pr-state)`; the failing Rust tests. The daemon-rpc assignment hooks, the `PrWatcher` removal and their RPC test are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (door behaviour); the inbox is the scripted inbox double
**Concurrent with:** n4, n5, n6, n8, n9, n10 (wave 2)
**Blocks:** none
**Flat-deps gate:** rows 5, 6, 8 (and late P146) for the two assignment paths. Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`failing_checks_on_an_items_pr_are_an_item_change`** — `packages/tddy-work-queue/tests/pr_state_acceptance.rs`
  Scripted inbox reports checks failed: lint, test → `pr.checks` danger, one `work_queue` activity naming them.
- **`a_merged_pr_marks_its_item_merged`** — `packages/tddy-work-queue/tests/pr_state_acceptance.rs`
  `pr_status` merged; readiness of dependents met.
- **`a_pr_read_again_unchanged_writes_nothing`** — `packages/tddy-work-queue/tests/pr_state_acceptance.rs`
  A repeated inbox event for an unchanged PR leaves the revision and the activities as they were.
- **`unassigning_a_pr_stops_its_sync_and_clears_its_signals`** — `packages/tddy-work-queue/tests/pr_state_acceptance.rs`
  After unassign, inbox events change nothing.
- **`a_queue_owner_no_longer_receives_github_pr_records_for_its_items`** — `packages/tddy-daemon-rpc/tests/work_item_links_rpc_acceptance.rs`
  Assign through the RPC: no `PrWatcher` subscription for the owner.

## Green steps

1. Rebase onto n6's tip; n1's tests pass.
2. Diff rules (pure, unit).
3. PR source over the inbox port; acceptance.
4. Assignment paths: start/stop queue subscription, remove owner PrWatcher sync (after rows land).
5. Docs deltas.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The first read of an assigned PR is announced like any other change.** This replaces the planned quiet baseline. The `state-sync` door announces every change, and a PR newly on an item *is* a change to it; a quiet path would need a second door. The duplicate `PrWatcher`'s baseline rule guarded against is prevented instead by removing that watcher for queue owners. Alternative: a quiet-write flag on the door — rejected as a predecessor surface change.
- **The inbox is reached through a `PrSnapshots` port** the daemon fills from `GithubInboxReads`. The diff is a pure rule over `PrSnapshot`, so tests script snapshots without the inbox's cached-row types.
- **The assignment hooks and the `PrWatcher` removal are green's.** They live in `tddy-daemon-rpc/src/work_queue/links.rs` and `exec_tool/work_queue_tools/`, under flat-deps rows P126/P128, P138/P295, P146 and P151. The contract pins the behaviour in `tddy-work-queue`.
- Reuse the inbox (no polling).
- Keep `PrWatcher` code until P303 lands; only stop subscribing queue owners.
- **The inbox is followed by events, not on a timer.** Each repository's subscription has its own reader task that forwards every event as the inbox delivers it; one consumer reacts at once and handles whatever queued meanwhile as one burst (no timer, no GitHub request of its own — the sync re-reads only the named PR's rows, ETag-revalidated). Alternative: a 5 s drain loop like `PrWatchWiring::step` — rejected, it delays every change by up to the tick and is polling in all but name.
- **The assignment hooks hand the port the edited queue.** `QueuePrAssignments::reconcile(owner, &WorkQueue)` computes the PRs itself (`assigned_prs`); the hooks stay two lines and the daemon names no rules type. The PR sync is per OS user, behind `QueuePrSyncs::for_user`, attached late (`attach_queue_pr_syncs`) like the engine and the GitHub clients.
- **A restart re-arms from the stored queues.** The assignment map is in memory; `start_queue_pr_syncs` reconciles every queue that carries a PR at daemon start, so an assigned PR keeps syncing. Alternative: persist the map — rejected, the queue already is the record.
- **The RPC test drives unassign.** The RPC harness has no scripted inbox, so an assign over the RPC cannot read its PR. The assign path is proved at the `QueuePrHost` level with a scripted inbox (assignment → state on the item → an announced change reaches it, and the same after a restart); the RPC test proves the hook tells the queue's own sync. It replaces the planned `a_queue_owner_no_longer_receives_github_pr_records_for_its_items`: the field that held the owner's `PrWatcher` is gone, so that property is structural.
- **`#1696`'s deferred item is narrowed, not closed.** Pull-request changes are announced through the door (`pr.*` signals); the remaining announcements (reorder, parents, land, propagate, refusal, schedule firing, group-stack changes) stay for the sweep node.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-pr-state-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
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
