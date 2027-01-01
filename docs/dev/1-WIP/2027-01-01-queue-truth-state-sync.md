# Changeset: The queue's own state — daemon-set item signals, a change log and one activity per change (first source: session lifecycle)

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four packages (changeset-format, work-queue, daemon wiring, workqueue-web), a bus subscriber with ordering (latest state wins per item and key), a store-format addition
**Snapshot mode:** full
**Streak:** `#queue-truth` n1/12 — branch `feature/queue-truth/state-sync`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-changeset-format` (`packages/tddy-changeset/format`)
- `tddy-work-queue` (+ `rules`, `api`)
- `tddy-daemon` (runtime wiring)
- `tddy-workqueue-web`, `tddy-storybook`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-state-sync.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-state-sync.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-state-sync-initial-discovery.md`](2027-01-01-queue-truth-state-sync-initial-discovery.md)

## Summary

The work queue gains state the daemon owns and keeps current: **signals** on each item (keyed, toned, attributed to the source that set them, never writable by an agent's badge tools) and a **change log** on the queue. Every write goes through one door in `tddy-work-queue` that diffs the item, writes only when something changed (so the revision — and with it `WatchWorkQueue` and the queue view — moves only on a real change), and publishes one `work_queue` activity per change to the queue's owner. The first source is the session lifecycle of the item's own session: waiting on a question or a permission prompt, idle after its turn, running again, ended — taken from the notification bus the daemon already publishes, for sessions on the queue's own host.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- The queue record (`<data>/sessions/<owner>/work-queue.yaml`, `tddy-changeset/format/src/session_work_queue.rs`) holds the plan only: items, parents, needs, agent badges/labels, explicit status, schedules, `revision`.
- Outside events never change it: session lifecycle (`PendingQuestion`, `ActivityStatus`, `BecameIdle`/`BecameActive`, `SessionEnded` on the bus, `tddy-daemon-kernel/api/session_notification.rs:26-92`) reaches the orchestrator only as separate watch kinds, and nothing maps them onto the linked item.
- `work_queue` activities (`tddy-daemon-rpc/src/work_queue/activity.rs`) exist only for reorder, parents, land, propagate, refusal, firing and group-stack changes; add/update/status/badges/links/needs publish nothing.
- The view refreshes through a file watch on the record (`queue_changes.rs`, `queue_watch.rs`) — any write that bumps the revision reaches it.

**State B:**

- `WorkItem.signals: Vec<ItemSignal { key, text, tone, source, since_unix_ms }>` — daemon-owned, keyed by source namespace (`session.lifecycle` here; later nodes add `pr.*`, `limits.*`, `worktree.*`, `trunk.*`, `report.*`).
- `WorkQueue.changes`: the last 200 `QueueChange { revision, at_unix_ms, item_id, key, before, after, source }`, appended in the same write as the signal.
- `QueueStateSync` (port in `tddy-work-queue/api/state_sync.rs`, door in `src/state_sync/door.rs`): `apply(queue, item_id, writes) -> Vec<QueueChange>`; a write that changes nothing writes nothing and publishes nothing.
- Each change is announced as one `QueueActivity` through the `QueueActivitySink` port (`wakes_the_owner` for a `warning`/`danger` signal); the daemon raises it as a `work_queue` notification on the owner's session (`ATTENTION_REQUIRED` / `ACTIVITY`).
- `QueueLifecycleSync` (`src/state_sync/lifecycle.rs`) records the item's own session's `SessionLifecycle` under `session.lifecycle`; the session's item comes from a `SessionItemResolver` the daemon fills from participant metadata (`work_item_id`, `orchestrator_session_id`). The bus subscriber that maps a `SessionNotification` to a `SessionLifecycle` is the daemon's (`tddy-daemon/src/runtime/queue_state_sync.rs`).
- The queue view shows signals on the row beside the agent's badges, marked as set by tddy (`WorkItemRowBadges.tsx`).

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and code issues this change runs into.

### ⚠ DURING — Session notifications — three follow-ups left open — [`2026-08-29-session-notifications-three-follow-ups-left-open.md`](../todo/2026-08-29-session-notifications-three-follow-ups-left-open.md)

The subscriber added here is a plain bus subscriber; it does not touch the presenter elicitation path or the Telegram labels the entry is about. Recorded, not fixed here.

### ℹ ANSWERED — The work-queue graph is not live — [`2026-11-23-work-queue-graph-is-not-live.md`](../todo/2026-11-23-work-queue-graph-is-not-live.md)

Not fixed here (line edges are not state this node stores). The door is the place a later node can write line-edge changes so the graph refreshes through `WatchWorkQueue`; the entry stays open.

## Scope

- [ ] **Model**: `ItemSignal`, `QueueChange` and their limits in `tddy-changeset-format`; serde-additive (old records read with none).
- [ ] **Door**: `QueueStateSync` port + store-backed door with diff, revision, change log and activity.
- [ ] **Lifecycle source**: bus subscriber mapping the item session's lifecycle to `session.lifecycle`, same host.
- [ ] **Wiring**: the daemon registers the subscriber on its bus and hands the door the host's publisher (`tddy-daemon/src/runtime`).
- [ ] **View**: signals on the queue row, marked as tddy's.
- [ ] **Docs**: `pr-stacking.md` § Item signals and the change log; `session-notifications.md` § Work-queue changes gains the signal change.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `ItemSignal`, `QueueChange`, fields on `WorkItem`/`WorkQueue` | none |
| `packages/tddy-work-queue/rules/src/item_signals.rs` | new — pure apply/diff, limits, tone→kind rule | none |
| `packages/tddy-work-queue/rules/src/lib.rs` | edit — `mod` line | none |
| `packages/tddy-work-queue/api/state_sync.rs` | new — `QueueStateSync` port, `SignalWrite`, `SessionItemRef` | none |
| `packages/tddy-work-queue/api/lib.rs (or the api root module)` | edit — `mod` line | none |
| `packages/tddy-work-queue/src/state_sync/{mod,door,lifecycle}.rs` | new — door over `WorkQueueStore`, lifecycle subscriber | none |
| `packages/tddy-work-queue/src/lib.rs` | edit — `mod` line | none |
| `packages/tddy-work-queue/tests/state_sync_acceptance.rs` | new — acceptance | none |
| `packages/tddy-session-lifecycle/src/queue_state_sync.rs`, `src/queue_state_sync/{lifecycle_of,publisher,resolver,subscriber}.rs` | new — the bus adapter: notification → `SessionLifecycle`, the activity sink over the bus, the session→item resolver (the session's changeset names its orchestrator; the owner's queue names the item), the bus subscriber (moved here from the plan's `tddy-daemon/src/runtime/queue_state_sync.rs`; see Decisions) | none |
| `packages/tddy-session-lifecycle/{BUILD.bazel,src/lib.rs}` | edit — `mod` line; the work-queue `:api` and `rules` labels | none |
| `packages/tddy-work-queue/api/state_sync.rs`, `src/state_sync/lifecycle.rs` | edit — the `SessionLifecycleRecorder` port the subscriber calls, and `QueueLifecycleSync`'s impl of it | none |
| `packages/tddy-daemon/src/runtime/mount_host/open_shared.rs` | edit — builds the door per OS user and chains the subscriber onto the bus beside the others (`bus.with_subscriber`): composition only | none (verified: not a P303 file) |
| `packages/tddy-session-lifecycle/tests/agent_run_record_acceptance.rs` | edit — the flaky `an_exited_agent_records_ended_with_its_outcome_and_stamps_updated_at` awaits the recorder's stop, not a poll (see Decisions) | none |
| `packages/tddy-workqueue-web/src/workQueue.ts, WorkItemRowBadges.tsx` | edit — parse and show signals | none |
| `packages/tddy-workqueue-web/cypress/component/WorkItemSignalsAcceptance.cy.tsx` | new — component acceptance | none |
| `packages/tddy-storybook/src/tddy-workqueue-web/WorkItemList.stories.tsx` | edit — a row with signals | none |

## Responsibility

- Owns `ItemSignal`, `QueueChange`, `MAX_RECENT_QUEUE_CHANGES` (format) and `WorkItem.signals` / `WorkQueue.changes`; signals reuse `BadgeTone` and name their source as text.
- Owns the `QueueStateSync` port and its store-backed door `StoreStateSync` — **the one write path every later source uses** — and the `QueueActivitySink` and `SessionItemResolver` ports the daemon fills.
- Owns the `work_queue` activity for a signal change (text, kind rule) and its publish from the door.
- Owns `QueueLifecycleSync`, `SessionLifecycle` and the `session.lifecycle` key: waiting on permission / question, idle after its turn, running, ended; and the daemon's bus adapter that maps a notification onto it.
- Owns the row rendering of signals in the queue view.

## Boundaries

- Does not route writes to another host — a session on another host than its queue is left for n4 `cross-host-sync` (same-host only here; the subscriber refuses nothing, it simply has no route and says so in its log).
- Does not detect a usage-limit stop (n8), take session reports (n11), PR state (n7), readiness limits (n6), worktree state (n10) or trunk state (n12).
- Does not edit `tddy-daemon-rpc` (`activity.rs`'s `WorkQueueChange` and its publish sites stay as they are) nor any file a flat-deps row touches.
- Does not add an agent tool; agents read signals through the queue record (`GetWorkQueue`/`WatchWorkQueue` json) and hear changes through `work_queue` activities.
- Does not give an agent a way to set or clear a signal: the badge tools act on `badges` only.

## Placement

**Streak:** `#queue-truth` — n1 of 12
**Unit:** stack `state-sync` — position 1 of 10 (**n1** · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11 · n12)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stack root — nine nodes build on its door and its signal model (n4–n10 directly, n11 and n12 also through n4/n5 and n6).

## Dependencies

None in the streak: this PR consumes no other node's surface or behaviour.

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_changeset_format::changeset::{ItemSignal, QueueChange, MAX_RECENT_QUEUE_CHANGES}` and the two new fields, serde-additive.
- `tddy_work_queue_rules::item_signals::{apply_signal_writes, wakes_the_owner, lifecycle_signal, SignalWrite, SignalValue, SignalRefusal, SessionLifecycle}` with bodies `todo!()`-free but returning no change (`// TODO(state-sync): implement`).
- `tddy_work_queue::api::state_sync::{QueueStateSync, QueueActivitySink, SessionItemResolver, SessionItemRef, QueueActivity, StateSyncError}` and `tddy_work_queue::state_sync::{StoreStateSync, QueueLifecycleSync}` constructors; `WorkItemSignal` in `tddy-workqueue-web/src/workQueue.ts`.
- The failing acceptance tests below (Rust + one Cypress component spec).

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — every test drives the door over an in-memory `Fs` store and a recording publisher; no other node is involved
**Concurrent with:** n2 `merge-method`, n3 `open-pr` (PR numbers replace these in pass 2)
**Blocks:** n4–n10 directly (they write through this door), n11 and n12 through n4, n5 and n6
**Flat-deps gate:** none — no open allowlist row edits a file in this footprint; greenable as soon as pass 2 is done

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_session_waiting_on_a_permission_prompt_marks_its_item_and_tells_the_queue_owner`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  A `PendingQuestion` (permission) for the item's session sets `session.lifecycle` = waiting on a permission prompt (warning), bumps the revision once, appends one change and publishes one `ATTENTION_REQUIRED` `work_queue` activity on the owner's session naming the item.
- **`the_same_state_reported_again_writes_nothing_and_announces_nothing`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  A repeated identical lifecycle leaves revision, change log and publisher untouched.
- **`a_session_that_ends_replaces_its_waiting_signal`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  `SessionEnded` after a wait gives one change `waiting → ended (<outcome>)`, tone by outcome.
- **`a_session_idle_after_its_turn_is_shown_idle_and_does_not_wake_the_owner`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  `BecameIdle` after `Done` sets `idle after its turn` (info) and publishes an `ACTIVITY`-kind record.
- **`a_session_of_no_work_item_changes_no_queue`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  A session whose metadata names no item writes nothing anywhere.
- **`a_new_signal_is_set_and_recorded_as_a_change_at_the_next_revision`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  A set writes the signal with source and `since`, and one change stamped one past the queue's revision.
- **`signals_and_badges_are_separate_sets`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  A signal and an agent badge of the same key live apart; set and clear never touch `badges`; a clear is a change to nothing.
- **`a_write_that_leaves_a_signal_as_it_was_is_no_change`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  Same text and tone: no change, `since` unmoved.
- **`the_change_log_keeps_only_the_most_recent_changes`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  205 changes leave the newest 200, oldest dropped first.
- **`an_over_long_text_is_refused_never_truncated`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  A batch with one text over 80 characters is refused whole; the queue is unchanged.
- **`a_write_to_an_item_the_queue_does_not_hold_is_refused`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  Unknown item → `UnknownItem`.
- **`warnings_and_dangers_wake_the_owner_and_nothing_else_does`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  Tone → wake rule.
- **`a_sessions_lifecycle_reads_as_a_lifecycle_signal`** — `packages/tddy-work-queue/rules/tests/item_signals_unit.rs`
  Each `SessionLifecycle` → its text and tone under `session.lifecycle`.
- **`a queue row shows the signals tddy set, apart from the agent's badges`** — `packages/tddy-workqueue-web/cypress/component/WorkItemSignalsAcceptance.cy.tsx`
  A watched snapshot carrying a signal renders it with its tone and `data-set-by=tddy`; the agent's badge carries no such marker.
- **`a newer copy of the queue that clears a signal removes it from the row`** — `packages/tddy-workqueue-web/cypress/component/WorkItemSignalsAcceptance.cy.tsx`
  Revision 6 without the signal removes it; the badge stays.

## Green steps

1. `/pr-stack-rebase` (stack root: onto `origin/master`), then confirm the baseline builds: `scripts/bazel-run.sh build //packages/tddy-work-queue:all //packages/tddy-changeset/format:all`.
2. Implement `item_signals` in `rules` (apply, diff, limits, change-log ring) until `item_signals_unit` passes.
3. Implement `StoreStateSync` over `WorkQueueStore::update`: diff inside the record lock, write only on change, publish after the write returns (never inside the lock).
4. Implement `QueueLifecycleSync` (resolve the item, write `lifecycle_signal` through the door as `session-lifecycle`) until `state_sync_acceptance` passes.
5. Wire it in `tddy-daemon/src/runtime/queue_state_sync.rs` (sink, resolver, bus subscriber with its notification → lifecycle mapping and a unit test) and chain it in `mount_host/open_shared.rs`; build `//packages/tddy-daemon:all`.
6. Web: parse `signals` in `workQueue.ts`, render in `WorkItemRowBadges.tsx`, story; run the component group holding `WorkItemSignalsAcceptance`.
7. Update `pr-stacking.md` and `session-notifications.md` through this changeset's doc deltas (wrap moves them).
8. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
9. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **Signals are a new field, not reserved badge keys.** Alternatives: reuse `badges` with a `tddy:` key prefix (zero web change, but the agent's 8-badge limit and `work_item_clear_badge` would then govern daemon state), or per-channel typed fields only (every later node edits the row). A separate keyed list keeps agent and daemon state apart and lets every later node add a key without a web change.
- **The change log lives in the record**, so the one atomic write carries both the state and its history and the file watch already refreshes the view. Alternative: a side `.jsonl` (unbounded, second write, can diverge).
- **Activities are published by the door, not by a file-diff observer.** A diff observer would catch every writer but lose the actor and source; the door knows both. Existing publish sites in `tddy-daemon-rpc` are left alone (flat-deps rows P126/P128/P151/P146 touch them) — TODO at wrap: fold `activity.rs` onto the door once those rows land.
- **No structured payload on `SessionNotification`** (129 struct literals across crates would change); the activity carries text naming queue, item and revision, and the structured change is read from `WorkQueue.changes`.
- **Same host only here**; the cross-host route is n4, so the foundation stays reviewable.
- **`tddy-work-queue` takes no new dependency** (no `Cargo.lock` repin): the door speaks through its own `QueueActivitySink` and `SessionItemResolver` ports, and the bus adapter (notification → `SessionLifecycle`) lives in the daemon's wiring, the one place that already links the bus. Alternative: the subscriber in `tddy-work-queue` over `tddy-session-activity:api` + `tddy-daemon-kernel:api` (a repin, and the queue crate would learn the bus's vocabulary).
- **Flat-deps P303 (asked 2027-01-01):** this node edits none of P303's files; the subscriber is chained in `tddy-daemon/src/runtime/mount_host/open_shared.rs`.
- Risk (late flat-deps rows): P303 (session-lifecycle → session-activity, the watch and notification wiring files) and P282/P284/P289 (`session_notifications.rs`) may move the bus registration this node adds to; the registration is in `tddy-daemon/src/runtime`, not in those files, so the overlap is a rebase, not a wait.

- **The bus adapter lives in `tddy-session-lifecycle`, not in `tddy-daemon` (worker; accepted by the orchestrator 2027-01-01).** `packages/tddy-daemon/CLAUDE.md`: the daemon is wiring only — no adapter or port implementation, however small. `tddy-session-lifecycle` owns the bus and already links the work-queue `:api`. Alternatives: `tddy-daemon/src/runtime/queue_state_sync.rs` (the plan; forbidden by that CLAUDE.md); `tddy-work-queue` (three new dependencies — `anyhow`, the daemon-kernel and session-activity `:api` — and a `Cargo.lock` repin, against the no-new-dependency decision above).
- **`tddy-session-lifecycle` reaches the door through a port, not the implementation crate (worker).** Both crates are `deep_module`s and a deep module never depends on another's implementation (flat-dependencies; rows are frozen). The work-queue `:api` gains `SessionLifecycleRecorder`, `QueueLifecycleSync` implements it, the subscriber takes a factory of recorders per OS user, and `tddy-daemon` (wiring) builds the door, the resolver and the sink into one. Alternative: a new allowlist row for the edge (frozen; cutting it later is a new node).
- **The flaky `an_exited_agent_records_ended_with_its_outcome_and_stamps_updated_at` (worker; orchestrator's rule: no sleep, no poll).** Not a wrong final state: `record_agent_runs` documents that a run's start and end travel on two channels ordered by `seq`. When the end overtakes the start, the recorder writes `ended` and the start's arrival then stamps `updated_at` (`stamp_agent_stop_time_on`), so the test — which polled the record and read the stamp at once — could read the stamp in between. A reader can see an ended run with its stamp a moment late; closing that in production means holding an end for a start the recorder cannot know is coming, or stamping the end of a run never recorded running, which contradicts `record_agent_ended_on`'s tested contract ("an end without a running record leaves `updated_at` alone"). So the channels are legitimately unordered and the test awaits events: the manager's `agent_ends()` announcement, then the recorder's own stop (drop the manager, await the forwarder's `JoinHandle`, the barrier this file's `ARecorder::finishes` already uses), after which the record and the stamp are final and asserted directly. Alternatives: `eventually` on the stamp (a poll); a sleep (never); reordering the recorder (above).
- **No local build (worker; orchestrator-accepted pattern).** A fresh worktree's first Bazel build hung in crate_universe's splice ("Computing main repo mapping"/"currently loading") for over 10 minutes (static.crates.io does not answer from this host), so it was stopped and every gate is read from CI on the PR's head; the draft already carried `#forcebuild`. Only `rustfmt` ran locally.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-state-sync-initial-discovery.md`)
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
