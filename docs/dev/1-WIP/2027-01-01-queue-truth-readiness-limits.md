# Changeset: Readiness holds — CI slot caps, lane caps, disk floors and host shutdown hold items, shown as the reason they are not ready

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several packages, new readiness holds with sources (host roster, inbox checks, lifecycle signals), a store-format addition
**Snapshot mode:** full
**Streak:** `#queue-truth` n6/12 — branch `feature/queue-truth/readiness-limits`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-changeset-format`
- `tddy-work-queue`
- `tddy-tool-engine`
- `tddy-daemon-rpc`
- `tddy-tools`
- `tddy-service-interface`
- `tddy-daemon`
- `tddy-workqueue-web`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-readiness-limits.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-readiness-limits.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-readiness-limits-initial-discovery.md`](2027-01-01-queue-truth-readiness-limits-initial-discovery.md)

## Summary

Readiness today is only unmet `needs`. This node adds **holds**: queue-level limits (`WorkQueue.limits { ci_slots, lane_cap, disk_floor_bytes }`, set by the owner with `work_queue_set_limits`) and host facts (free disk, scheduled shutdown from the host roster) evaluated into `limits.*` signals through n1's door, and read by waves/readiness: an item whose needs are met but which a hold keeps back reads *held: <reason>*, the Start control warns with it, and each hold's arrival and release is a `work_queue` activity.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- Readiness = binding needs only (`rules/src/waves.rs:194`).
- Disk floor 25 GiB enforced only for group member worktrees (`tddy-worktree-service/api/filesystem_space.rs:16`).
- No CI slot or lane caps; host shutdown is a `Host` notification to the roster owner only.

**State B:**

- `WorkQueue.limits` (all optional) and a pure `holds` evaluator in `rules/src/readiness_holds.rs`: CI slots = items whose PR head has queued/running checks (inbox rows); lane = items whose `session.lifecycle` is running (n1's signal); disk = the item session's host free bytes vs floor; host = scheduled shutdown within the window.
- `limits.*` signals written through the door by `src/state_sync/limits.rs` on each relevant event (inbox check event, lifecycle change, roster poll).
- `queue_waves` readiness carries holds; `work_queue_waves`, `work_queue_status` and the row's readiness text show them.

## Scope

- [x] Model + `work_queue_set_limits` tool/RPC.
- [x] Holds evaluator + sources (roster-fed facts and lifecycle / roster-update / limits-edit refresh, no timer; the CI-slot fact is `#queue-truth` 7/12's — see Decisions).
- [x] Readiness output + view text + Start warning.
- [ ] Docs § Readiness holds.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `QueueLimits` | none |
| `packages/tddy-work-queue/rules/src/{readiness_holds.rs (new), waves.rs}` | new/edit | none |
| `packages/tddy-work-queue/src/state_sync/limits.rs` | new — sources → signals | none |
| `packages/tddy-work-queue/src/inbox_reads.rs` | edit — holds in the status view | none |
| `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs` | new | none |
| `packages/tddy-tool-engine/src/work_queue_limits_tools.rs` | new — `work_queue_set_limits` | none |
| `packages/tddy-tool-engine/src/{lib.rs, work_queue_tools.rs, work_queue_tools/{defs,args,caller_records}.rs, read_only.rs}` | edit — register `work_queue_set_limits`, its args and its op | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/ops/limits_ops.rs` | new — handler | none (new file) |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/{ops.rs, ops/waves_ops.rs, group_ops/status_rows.rs}` | edit — the tool's arm, holds in the waves and status answers | P126/P128 (row 5), P151 (row 6) |
| `packages/tddy-daemon-rpc/src/work_queue/{limits.rs (new), waves.rs, ports.rs, service.rs}`, `src/test_util/work_queue_service.rs`, `tddy-work-queue/api/rpc.rs` | new/edit — the `SetWorkQueueLimits` RPC, holds in the waves view | none |
| `packages/tddy-tools/src/exec_tool_admission.rs` | edit — the new tool name in one `#[cfg(test)]` catalogue list only (P383 #1711 touches the same file; whichever lands second rebases) | P383 #1711 |
| `packages/tddy-tools/tests/pr_stack_tool_dispatch_acceptance.rs`, `packages/tddy-tool-engine/tests/{work_queue_tools_catalogue,work_queue_access}.rs`, `packages/tddy-daemon-rpc/whole/{worktree-tests,wiring-tests}/tests/*.rs` | edit — the new tool name in the catalogue lists | none |
| `packages/tddy-service-interface/proto/work_queue.proto` | edit — `SetWorkQueueLimits`, holds on status/waves | none |
| `packages/tddy-daemon/src/runtime/{queue_sync.rs, queue_sync/holds.rs (new), mount.rs}` | new/edit — the roster-fed `HoldFactsSource`, refresh on lifecycle / roster update / limits edit, no timer | none |
| `packages/tddy-workqueue-web/src/{readinessHolds.ts (new), WorkQueueLimits.tsx (new), WorkItemRow.tsx, WorkQueueToolbar.tsx, WorkQueueView.tsx, workQueue.ts}` | new/edit — held reason, Start warning, limits popover (in the toolbar: `WorkQueueStatusBar` lives in `tddy-session-web` and has no queue) | none |
| `packages/tddy-client-web/src/gen/work_queue_pb.ts`, `packages/tddy-rust-typescript-tests/gen/work_queue_pb.ts` | regenerated — `scripts/generated-code.sh write` | none |

## Responsibility

- Owns `QueueLimits`, the holds evaluator, `limits.*` keys, `work_queue_set_limits`, holds in readiness outputs and the view.

## Boundaries

- Does not hold on trunk health or base freshness (n12 adds those holds on this surface).
- Does not stop or refuse a running session; holds are readiness, not enforcement.
- Does not change schedule conditions.

## Placement

**Streak:** `#queue-truth` — n6 of 12
**Unit:** stack `state-sync` — position 4 of 10 (n1 · n4 · n5 · **n6** · n7 · n8 · n9 · n10 · n11 · n12)
**Base:** `feature/queue-truth/target-sync` (n5)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1: holds are written through n1's door and the lane count reads n1's `session.lifecycle` signal.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door, `ItemSignal`, `session.lifecycle` | writes `limits.*`; counts running lanes from `session.lifecycle` | add lifecycle mapping or change the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_changeset_format::changeset::QueueLimits` and `WorkQueue.limits`; `tddy_work_queue_rules::readiness_holds::{evaluate_readiness, hold_signals, Hold, HoldFacts, HostFacts, ItemReadiness, SHUTDOWN_WINDOW, *_KEY}`; the `HoldFactsSource` port; `ReadinessHoldsSync` — bodies `TODO(readiness-limits)`; the failing Rust tests. The `work_queue_set_limits` tool, its handler, the proto fields and the web spec are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — the lane-cap test drives lifecycle through n1's subscriber
**Concurrent with:** n4, n5, n7, n8, n9, n10 (wave 2)
**Blocks:** n12 `trunk-readiness` (adds trunk holds on this surface)
**Flat-deps gate:** rows 1, 2 (admission), 5, 6 (daemon-rpc routing/shape). Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`an_item_past_the_ci_slot_cap_is_held_with_the_reason`** — `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs`
  Cap 2, two items with running checks: a third ready item reads held: CI slots 2/2.
- **`a_released_hold_makes_the_item_ready_and_is_announced`** — `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs`
  Checks finish → hold released → one change + activity.
- **`a_host_below_the_disk_floor_holds_items_whose_session_runs_there`** — `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs`
  Roster fake reports 10 GiB free, floor 15 GiB.
- **`a_host_shutting_down_holds_new_starts_on_it`** — `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs`
  Scheduled shutdown within the window → held: host shutting down at …
- **`the_lane_cap_counts_running_sessions`** — `packages/tddy-work-queue/tests/readiness_limits_acceptance.rs`
  Lane cap 2 with two running lifecycles holds the third.
- **`holds_never_replace_unmet_needs`** — `packages/tddy-work-queue/rules/tests/readiness_holds_unit.rs`
  An item with an unmet need reports the need, not the hold.
- **`a_queue_without_limits_holds_nothing`** — `packages/tddy-work-queue/rules/tests/readiness_holds_unit.rs`
  No limits → every item ready.
- **`a_host_below_its_floor_holds_only_the_items_that_start_there`** — `packages/tddy-work-queue/rules/tests/readiness_holds_unit.rs`
  Per-host, not queue-wide.
- **`hold_signals_set_each_held_kind_and_clear_the_others`** — `packages/tddy-work-queue/rules/tests/readiness_holds_unit.rs`
  A released hold's signal is cleared.
- **`a held item's Start warns with the hold`** — `packages/tddy-workqueue-web/cypress/component/WorkQueueReadinessHoldsAcceptance.cy.tsx`
  Readiness text and Start warning name the hold.

## Green steps

1. `/pr-stack-rebase` onto n4's tip (its predecessor); confirm n1's tests pass (behaviour need).
2. Model + pure evaluator with unit tests.
3. Sources in `state_sync/limits.rs` (inbox check rows, lifecycle signals, roster port).
4. Readiness outputs (`inbox_reads.rs`, waves), proto fields.
5. Tool + handler + admission (after rows 1, 2, 5, 6 land).
6. View: held reason, Start warning, limits popover.
7. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
8. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The contract pins the Rust rule and the refresher; the tool, its daemon-rpc handler, the proto and the web spec are green's.** The handler's routing files sit under flat-deps rows P126/P128 and P151, and the tool's admission test waits on #1711. Writing them now would put row-gated edits in a commit CI can't yet check. The behaviour is pinned by the Rust tests. Alternative: a tool definition stub now — rejected, because it would be offered to no one until the handler exists.
- **An item in flight is never held.** An item whose session runs or whose checks run counts against the limits and reads ready itself. Holds are readiness for starting, never a stop.
- **No `tddy-tools/src/exec_tool_admission.rs` edit (flat-deps, 2027-01-01).** After P383 (#1711), `work_*` tool definitions stay in `tddy-tool-engine/src/`, and a new queue tool needs no edit in `tddy-tools/src`; only its name goes in `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. This node needs #1711.
- Holds are readiness, not enforcement — the orchestrator decides; an enforcing refusal is a future enhancement.
- Limits live on the queue (one orchestrator's policy), host facts come from the roster.
- **Green did not wait for #1711 (orchestrator, 2027-01-02).** `packages/tddy-tools/src/exec_tool_admission.rs` gets the one test-list line; if #1711 lands first the name goes in the list it leaves, and whichever lands second rebases.
- **Holds are written as `limits.*` signals and read back from them.** The view, the tool and the RPC show the stored signals' texts (`hold_texts`), so they need no host facts; only the writer does. Tone is `Info` — a hold wakes no owner.
- **The CI-slot fact is `#queue-truth` 7/12's.** It needs the GitHub inbox's running checks, which that node's per-queue inbox subscription brings; the daemon fills `items_with_running_checks` empty until then (TODO in `queue_sync/holds.rs`), so no item counts against CI slots here. Lane cap, disk floor and shutdown are live.
- An item is taken to start on the queue's own host (an unstarted item has no target); a disk/shutdown hold therefore reads the roster entry of this daemon.
- **Refresh is event-driven only (orchestrator, 2027-01-02): no timer.** Session lifecycle changes, host-roster updates (a host's disk and shutdown ride on them) and limit edits (tool and RPC) trigger it; a lagged roster feed re-reads every queue seen. Every fact the evaluator reads has an event except the running-check set, which waits for `#queue-truth` 7/12's inbox subscription.
- The limits popover is in the queue toolbar, not the status bar, because the status bar sits in another package with no queue at hand.
- **A second `#forcebuild` was posted (orchestrator, 2027-01-02)** because the push to `f435810794` triggered no run in 25 minutes, though GitHub held the head. The run it cancelled was on the superseded head `5dc6d4b76b`.
- **Standing permission for `#forcebuild` (orchestrator, 2027-01-02).** Pushes to this draft start no run, so when the newest head has none after three minutes one `#forcebuild` is posted without asking; it can only cancel runs on superseded heads. Marking the PR ready ends the problem — a ready PR builds on every push.
- Risk: rows 1, 2, 5, 6.

## Validation Results

`/validate-changes` run 2027-01-02 on `fa9aba997a` (no local build: the host's disk is under the floor, CI verifies).

- **Snapshot mode:** full (off).
- **Stack gate:** base is `master` (#1696, #1700, #1701 merged); `git log origin/master..HEAD` holds only this PR's commits. The branch is behind `master`'s tip; `/pr-wrap` rebases it.
- **Boundary:** `## Responsibility` delivered (limits model, evaluator, `limits.*` signals, tool, RPC, readiness outputs, view, daemon sources). Nothing from `## Dependencies` implemented here; no trunk hold (`## Boundaries`). CI-slot facts are the one deferral: `#queue-truth` 7/12 brings the inbox subscription (TODO in `queue_sync/holds.rs`, recorded in Decisions).
- **Files:** production files stay under 500 lines (`exec_tool.rs` 486); the two large acceptance-test files only gained the new tool name in a list.
- **Risks checked:** no `unwrap`/`expect`/`println!` in the new production code (the `unwrap`s added are in test helpers); no secrets; the refresh runs on events only (no timer); a facts failure is reported, never swallowed into "no holds".
- **Build:** first compile on CI found one error (`queue_sync.rs`, two resolver traits), fixed in `fa9aba997a`.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-readiness-limits-initial-discovery.md`)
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
