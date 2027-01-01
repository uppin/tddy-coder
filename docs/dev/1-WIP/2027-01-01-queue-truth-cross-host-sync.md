# Changeset: Item state written across hosts without the notification relay — a direct call to the queue's host, retried, never dropped

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — proto/contract change, cross-host transport with retry and ordering (latest state wins per item and key), a durable outbox, several crates
**Snapshot mode:** full
**Streak:** `#queue-truth` n4/12 — branch `feature/queue-truth/cross-host-sync`
**Implementer sizing:** [G] Sonnet · xhigh · [W] Opus · medium

## Affected Packages

- `tddy-service-interface`
- `tddy-work-queue` (+ `rules`, `api`)
- `tddy-daemon`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-cross-host-sync.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-cross-host-sync.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-cross-host-sync-initial-discovery.md`](2027-01-01-queue-truth-cross-host-sync-initial-discovery.md)

## Summary

n1's door writes only on the queue's own host. Here item state held by one daemon and owned by a queue on **another daemon** travels by a **direct call** to the queue's host (`WorkQueueSyncService.ApplyItemSignals`, a new proto service) — never through the notification relay or a hook-log follower. Writes wait in a durable outbox on the sending daemon, latest state per (item, key), and are retried with backoff until the queue's host acknowledges them; a route that keeps failing is announced to the operator, never dropped. (A Coder target, where no daemon runs, is n5 `target-sync`: it reaches the daemon holding the session first, and from there this route.)

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- **2027-01-01 incident (cause found by the orchestrator's investigation):** a child on a Coder target reported with `tddy-tools send`, which on a target appends to `.tddy/hooks.log`; the home daemon's hook-log follower (`tddy-agent-launch/src/remote_hook_follower.rs`) reads that log over `coder ssh`. The follower was not restarted on a lazy re-attach and one stalled silently, so every remote→home event was lost for nine hours. A fix PR is separate (branch `fix/remote-session-events-relay`). The Coder-target half of the requirement is n5 `target-sync`.
- Between daemons, remote→home events go only through `notification_relay` (`tddy-session-activity/src/notification_relay.rs`, transport `daemon-rpc/src/exec_tool/notification_relay.rs`), which has its own silent paths: the receiver skips unheld/unconcerned records with a `warn!` yet acks the batch (`notification_relay.rs:338-410`); no GitHub login advances the cursor (`passes.rs:276-287`); send failures log at info (`passes.rs:104-110`).
- Queue mutations by address are forwarded to the holding host (`forward_if_addressed`), but nothing sends daemon-originated item state.

**State B:**

- `RoutedItemRef` names an item and the daemon holding its queue; `RoutedStateSync` routes a write to the local store or to a `QueueHostRoute` port.
- `tddy.queue.ApplyItemSignals { github_user, queue, item, writes, origin_daemon_instance_id, sequence }` — an internal `ExecuteTool` name served only to a peer over the common room — applied on the queue's host through n1's door; duplicates (same origin + sequence) are applied once.
- An outbox on the session's host (`<sessions base>/queue-sync-outbox.json`, atomic rewrite) keeps the latest write per (queue, item, key) until acknowledged; retries back off 1 s → 60 s.
- A route failing for longer than 2 minutes publishes one `AttentionRequired` operator notification naming the queue host and the reason, and again on recovery.

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and code issues this change runs into.

### ⚠ DURING — A relay that goes idle mid-stream is not reported — [`2026-12-19-deaf-peer-relay-idle-unreported.md`](../todo/2026-12-19-deaf-peer-relay-idle-unreported.md)

This node bypasses the relay for queue state; the entry stays open for the relay itself.

### ⚠ DURING — Work item git tools reach only the queue owner's host — [`2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md`](../todo/2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md)

Different direction (owner acting on remote worktrees); not fixed here.

## Scope

- [x] **Contract**: the item-state call (`tddy.queue.ApplyItemSignals`, `sync_wire`); `QueueHostRoute` port; sequence and dedupe.
- [x] **Outbox**: durable, latest-state-wins, retry with backoff, resume on reconnect.
- [x] **Loud failure**: operator notification after the failure window, and on recovery.
- [x] **Serving**: the queue's host applies through n1's door; wiring in `tddy-daemon/src/runtime`.
- [x] **Lifecycle**: n1's subscriber now covers sessions on another host than their queue.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-work-queue/api/state_sync.rs` | edit — `QueueHostRoute`, `QueueHostRoutes`, `RemoteSignalsApplier`, `RoutedItemResolver`, `RouteAnnouncer::announce_waiting` (n1's file; this node adds, n1 owns the existing items) | none |
| `packages/tddy-work-queue/src/state_sync/{route.rs, outbox.rs, outbox_format.rs, service.rs, session_keyed.rs, routed_lifecycle.rs}` | new | none |
| `packages/tddy-work-queue/rules/src/{sync_retry.rs, sync_wire.rs}` | new — backoff and failure-window rule; the call's wire form | none |
| `packages/tddy-changeset/format/src/queue_sync_outbox.rs` (+ `api/mod.rs` re-export) | new — the outbox file's JSON record | none |
| `packages/tddy-session-lifecycle/src/queue_state_sync/{resolver.rs, publisher.rs}` | edit — `RoutedItemResolver` for `ChangesetItemResolver`; `RouteNoticePublisher` | none |
| `packages/tddy-daemon-rpc/src/exec_tool/{queue_sync.rs, notification_relay.rs, ports.rs}` (+ `exec_tool.rs`, `families.rs`) | new / edit — the peer route, the serving arm of the internal name | none |
| `packages/tddy-daemon/src/runtime/{queue_sync.rs, mount.rs, mount_host/open_shared.rs}` | new / edit — per-OS-user door, outbox and delivery loop; attaching the routes and the applier | none |
| `packages/tddy-work-queue/tests/{cross_host_sync_acceptance.rs, session_keyed_sync_acceptance.rs}`, `rules/tests/{sync_retry_unit.rs, sync_wire_unit.rs}`, `packages/tddy-changeset/format/tests/queue_sync_outbox.rs` | new | none |

## Responsibility

- Owns `WorkQueueSyncService`, `QueueHostRoute`, the outbox, the retry rule and the loud-failure notification.
- Owns cross-host delivery for every signal source (lifecycle now; reports, usage limit later ride on it).

## Boundaries

- Does not change or repair the notification relay (its silent-drop paths are recorded as a TODO with the evidence).
- Does not add a signal key or source.
- Does not forward the agent's queue tools (existing `forward_if_addressed`).

## Placement

**Streak:** `#queue-truth` — n4 of 12
**Unit:** stack `state-sync` — position 2 of 10 (n1 · **n4** · n5 · n6 · n7 · n8 · n9 · n10 · n11 · n12)
**Base:** `feature/queue-truth/state-sync` (n1)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked on n1: it routes n1's door and its tests exercise n1's door on the queue's host.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | `QueueStateSync` door, `SessionItemRef`, `ItemSignal`, the lifecycle subscriber | routes the subscriber's writes; serves remote writes through the door | change the door's diff, the signal model or the activity text |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_work_queue::api::state_sync::{RoutedItemRef, RemoteItemSignals, QueueHostRoute, RouteError, RouteAnnouncement, RouteAnnouncer}`; `tddy_work_queue::state_sync::{SyncOutbox, PendingBatch, RoutedStateSync, RemoteSignalsService}`; `tddy_work_queue_rules::sync_retry::{retry_delay, RouteHealth, HealthChange, FIRST_RETRY, MAX_RETRY, FAILURE_WINDOW}` — bodies `TODO(cross-host-sync)`; the failing tests. The proto (`work_queue_sync.proto`), its daemon service and the peer-route adapter are green's: they are the transport behind `QueueHostRoute`.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — the tests apply remote writes through n1's door (behaviour need); the transport is a two-host in-memory route, no LiveKit
**Concurrent with:** n5, n6, n7, n8, n9, n10 (wave 2)
**Blocks:** n11 `session-reports` (a report from a session held by another daemon travels this route); n5 `target-sync` uses it when the holding daemon is not the queue's host, but its tests inject the route, so no behaviour need
**Flat-deps gate:** none expected — footprint is tddy-work-queue, service-interface and tddy-daemon runtime. If pass 2 finds the peer client lives in `tddy-daemon-rpc` (`peer_routing`), rows P126/P128/P151 apply and are added here.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_session_on_another_host_marks_its_item_on_the_queues_host`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  Two in-memory daemons: a lifecycle write on B reaches A's record, and A tells the queue's owner.
- **`a_write_the_queue_host_cannot_take_waits_and_is_delivered_when_it_answers`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  A refuses twice, then answers: delivered once, acknowledged, never sent again.
- **`only_the_latest_state_per_item_and_key_is_delivered_after_an_outage`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  waiting → idle → ended during an outage reaches A as one change, `ended`.
- **`the_outbox_survives_a_restart`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  B reopened over the same disk delivers what waited.
- **`a_route_failing_past_the_window_is_announced_to_the_operator_and_again_on_recovery`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  Moved clock: nothing inside 2 min, one `Failing` past it, one `Recovered`.
- **`a_repeated_delivery_is_applied_once`** — `packages/tddy-work-queue/tests/cross_host_sync_acceptance.rs`
  Same origin + sequence twice → one change.
- **`retries_back_off_from_one_second_to_a_minute`** — `packages/tddy-work-queue/rules/tests/sync_retry_unit.rs`
  1, 2, 4 … 60, 60 s.
- **`a_failing_route_is_announced_once_past_the_window_and_once_on_recovery`** — `packages/tddy-work-queue/rules/tests/sync_retry_unit.rs`
  `RouteHealth` answers each change once.
- **`a_route_that_recovers_inside_the_window_announces_nothing`** — `packages/tddy-work-queue/rules/tests/sync_retry_unit.rs`
  Failure forgotten on delivery.

## Green steps

1. `/pr-stack-rebase` onto n1's tip; confirm n1's tests pass on it (behaviour need).
2. Proto + generated client/server; build `//packages/tddy-service-interface:all`.
3. `sync_retry` rule (pure) with unit tests.
4. Outbox (atomic rewrite through the `Fs` port, latest-state-wins), then the route and the serving handler over n1's door.
5. Loud-failure notification through the publisher port.
6. Daemon wiring: peer route adapter and service registration.
7. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
8. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **2027-01-02, transport kept in this PR; no new proto service.** The orchestrator ruled that a library with no transport is the layer split the PR boundary contract forbids, so the call, its serving arm and the daemon wiring land here. The call rides `ExecuteTool` under a second internal name (`tddy.queue.ApplyItemSignals`), served like the relay's two — only to a peer over the common room, addressed at the host, naming no session, carrying a relay token minted for the user the body names — instead of the planned `WorkQueueSyncService` proto. It is still a direct, acknowledged call to the queue's host, never the notification relay's log and cursors. Alternative: the proto service — it needs generated TS in two packages, Rust service registration across several crates and a daemon service entry, for the same peer forward and the same token check; none of that is verifiable on a host that cannot build. Cost: the wire form is JSON in `args_json` (`sync_wire`), not protobuf.
- **2027-01-02, an item on another host is named by its session.** A session started from another host's orchestrator records that orchestrator and its host, not the node it works (the node is linked to the session in the queue's own record). The sender names the item `session:<session id>` and the queue's host resolves it (`SessionKeyedDoor`). Alternative: record the node id on the child at spawn — a change to the spawn path and the changeset, in another node's code.
- **2027-01-02, the outbox record lives in `tddy-changeset-format` as JSON.** `tddy-work-queue` has no serde, and a new dependency edge needs a `Cargo.lock` repin that cannot run where this was built. The format crate already owns the changeset and work-queue file codecs and has `serde_json`, and `tddy-work-queue` reaches it through `tddy_changeset_api`. A hand-written line format was written first and dropped. Accepted by the orchestrator.
- **2027-01-02, applied sequences are a set, not a high-water mark.** Batches of different items may arrive out of order, and a later one must not make an earlier one look applied. The set keeps the last 4096 per origin; an older one arriving again is applied again, which changes nothing (the door answers no change for a signal that already stands).
- **2027-01-02, the delivery loop retries on a timer, not on a peer's `connected`.** Retries back off 1 s to 60 s (`retry_delay`); a peer reconnecting is delivered to within a minute. Reacting to the roster's `connected` needs a subscription this node does not own.

- **The contract is the Rust port, not the proto.** `QueueHostRoute` carries the batch, and the tests join two daemons through it in memory, so behaviour is pinned without a transport. `work_queue_sync.proto`, its daemon service and the peer-route adapter are the transport, written in green. Alternative: compile the proto now — that means generated code, the Generated-code check and a daemon edit, with no local build to verify them.
- **`RoutedItemRef` wraps `SessionItemRef`** instead of adding a host field to it, so `state-sync`'s types and tests are untouched.
- **Delivery is a pass the daemon drives** (`deliver_pending` on its retry timer and on a peer's `connected`). The library keeps no timers, so tests move a clock instead of sleeping.
- **A direct call, neither the relay nor a follower** — the operator's requirement: the 2027-01-01 loss was a stalled hook-log follower, and the relay has silent paths of its own (ack-on-skip). Alternatives: repair the follower (separate fix PR, `fix/remote-session-events-relay`) or the relay — both stay, but queue state no longer depends on either.
- **Split from `target-sync`**: daemon-to-daemon delivery and Coder-target delivery are different capabilities with different transports (RPC between daemons vs. reads over the target's remote shell); one node for both would be two complexity-5 changes in one PR.
- **Latest state wins per (item, key)** — signals are state, not history; history is the change log on the queue's host.
- Complexity 5: contract + transport + ordering. Boundary kept narrow (no new signal) to stay reviewable.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-cross-host-sync-initial-discovery.md`)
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
