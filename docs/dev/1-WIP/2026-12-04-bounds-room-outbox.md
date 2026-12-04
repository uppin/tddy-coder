# Changeset: one stuck LiveKit room no longer holds back every other room's broadcasts

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate (tddy-daemon-livekit), concurrency: per-room drains, latest-wins coalescing, deregistration races; publisher doubles with paused time
**Streak**: `#bounds` 11/13 — `feature/bounds/room-outbox`
**PR**: #1143 — https://github.com/uppin/tddy-coder/pull/1143
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-room-outbox-initial-discovery.md](./2026-12-04-bounds-room-outbox-initial-discovery.md) — Exploration 4 § Gap 1 (outbox row, session rooms never rejoin, Desktop quit) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md` | **⚠ DURING.** The outbox is a new module `room_outbox.rs`; `session_room.rs` changes are the deregistration call only. Shared-file conflict with standalone n2/n3 (whichever merges second rebases). |
| `packages/tddy-daemon-livekit/docs/code-issues/heavy-params-connect-common-room-publish-metadata.md` | **— Unrelated** (metadata publish params). |

## Affected Packages

- **tddy-daemon-livekit**: `src/room_outbox.rs` (new), `src/agent_room_ports.rs`, `src/session_room.rs` (deregistration), `src/common_room_supervisor.rs` (`RunningCommonRoom` drop)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-room-outbox.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-room-outbox.md)
- [docs/ft/daemon/session-agent-roster.md](../../ft/daemon/session-agent-roster.md)
- [docs/ft/daemon/session-room.md](../../ft/daemon/session-room.md)

## Summary

`RoomOutbox` replaces the process-wide unbounded `QueuedBroadcast` channel: one drain task per room, and
per (room, topic) a single slot holding the latest unsent frame (a newer roster replaces an older one).
`RoomBroadcast::publish` writes into the room's slot. A session room that closes or loses its connection
deregisters, dropping its slot and releasing its publishers. Dropping a `RunningCommonRoom` aborts its
discovery and participant tasks and closes its room. Depth and coalesced frames read on
`livekit.room_outbox`.

## Background

`agent_room_ports.rs:48-63` / `session_room.rs:1136-1145`: one `unbounded_channel::<QueuedBroadcast>()`
drained serially, awaiting a publisher that can take ≥ 15 s per failing frame; `RoomBroadcast::publish`
(`:18-43`) returns `Ok` at once, and each queued item keeps an `Arc` to a dead participant. Session rooms
never rejoin but keep their publishers registered (`session_room.rs:1479-1492`, `1593-1597`). At Desktop
quit `RunningCommonRoom` is dropped without `disconnect()` (`common_room_supervisor.rs:503-521`).

## Responsibility

- `tddy_daemon_livekit::room_outbox::{RoomOutbox (new, with_limits, offer, deregister), OutboxPublisher, ROOM_OUTBOX_LIMIT}` — per-room drains, latest-wins slots, deregistration.
- `impl OutboxPublisher for BroadcastPublisher`; `RoomBroadcast for SessionRoomRegistry` offering into `RoomOutbox` (replacing the process-wide unbounded `QueuedBroadcast` channel); session-room deregistration on close / connection loss.
- `impl Drop for RunningCommonRoom` (fields made `Option`, `disconnect` takes them — no behaviour change).
- Limit `livekit.room_outbox` (`Queue`; depth = rooms with an unsent frame, dropped = frames replaced unsent).

## Boundaries

- No rejoin of session rooms; no publisher change (n10); no counters (n13).

## Placement

**Streak:** `#bounds` — n11 of 13
**Unit:** stack `limits` — position 6 of 8 (n1 · n7 · n8 · n9 · n10 · **n11** · n12 · n13)
**Base:** `feature/bounds/livekit-publisher` (n10)
**Why stacked:** registers an n1 limit (written for livekit 0.7.47 — the n2 upgrade was dropped). Above n7–n10 for line order only (no dependency on n10: the drain uses the existing `BroadcastPublisher`).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` (#1131) limits | `LimitRegistry`, `LimitHandle`, `InFlight` | the outbox registers its limit | change the registry, its kinds or `LimitReading` |

## Draft PR contract

First push: `RoomOutbox` / `OutboxSlot` with `// TODO(room-outbox): implement`, `RoomBroadcast` holding an
outbox handle, an empty `Drop for RunningCommonRoom`, and the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (the limit test reads its registry).
**Concurrent with:** n7, n8, n9, n10
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [ ] Outbox with per-room drains and latest-wins slots
- [ ] Adoption by `RoomBroadcast`
- [ ] Session-room deregistration
- [ ] `RunningCommonRoom` drop
- [ ] Limit

## Technical Changes

### State A

- See Background; outbox users: agents topic roster broadcasts for every hosted session room.
- `common_room_supervisor.rs:433-490` rejoin loop; `:503-521` `disconnect`; tests from `:538`.

### State B

- Each room's broadcasts drain independently; a stalled room's slot holds only its latest frame per topic.
- A deregistered room's slot and publishers are gone; `RunningCommonRoom` drop aborts and closes.

### Delta

- New `src/room_outbox.rs`; `agent_room_ports.rs`; `session_room.rs` (deregistration); `common_room_supervisor.rs` (`Drop`).
- New `tests/room_outbox_acceptance.rs`; unit test in `common_room_supervisor.rs`.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(room-outbox)` bodies; do not
rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`.

1. **Per-room slots** — `packages/tddy-daemon-livekit/src/room_outbox.rs`. Replace the contract's single
   `queue` with `rooms: Mutex<HashMap<String, RoomSlot>>` where `RoomSlot { latest: Option<(Arc<dyn
   OutboxPublisher>, Vec<u8>)>, wake: Arc<Notify>, drain: JoinHandle<()> }`.
   - `offer(room, publisher, payload)`: lock; get or create the room's slot (creating spawns its drain on
     `self.runtime`); if `latest` is already `Some`, `self.limit.record_dropped()` (a roster replaced
     unsent); set `latest = Some(..)`; `wake.notify_one()`; update depth with `self.limit.set_depth(number
     of rooms whose latest is Some)`.
   - The drain loop: wait on `wake`; take `latest` (under the lock; update depth); publish it outside the
     lock; log a failure with the room name; loop.
   - `deregister(room)`: remove the slot, abort its drain, update depth (this drops its publisher `Arc`).
   → `./dev cargo test -p tddy-daemon-livekit --test room_outbox_acceptance`
2. **Adopt it** — `packages/tddy-daemon-livekit/src/agent_room_ports.rs`: `impl OutboxPublisher for
   BroadcastPublisher` (call its `publish`, map the error to `String`); replace `start_broadcast_outbox`
   and the `agents_outbox: OnceLock<UnboundedSender<QueuedBroadcast>>` field (`session_room.rs:1140-1145`)
   with a `OnceLock<RoomOutbox>` and `offer(session_id, publisher, payload)`. Delete `QueuedBroadcast`.
3. **Deregister** — in `session_room.rs`, where a room is closed (`close`, `close_for_worktree`) and where
   the serving task notices the connection ended (`:1479-1492`, the `TODO: rejoin instead` site), call the
   outbox's `deregister(session_id)` and drop the room's `BroadcastPublisher`s.
4. **`Drop for RunningCommonRoom`** — `packages/tddy-daemon-livekit/src/common_room_supervisor.rs`: set
   `participant_shutdown`, `abort()` every `JoinHandle` still held (`discovery.take()`, `participant.take()`),
   and if `peer_discovery` holds a room, spawn its `close()` on the current runtime (`Handle::try_current`).
   `disconnect` already takes the fields, so after it `Drop` finds nothing to do.
   → `./dev cargo test -p tddy-daemon-livekit --lib running_room_drop`
5. **Gates** — `./test -p tddy-daemon-livekit`; `./dev cargo clippy --no-deps -p tddy-daemon-livekit
   --all-targets -- -D warnings`; `./dev cargo fmt`.

Do **not**: make session rooms rejoin, change topics/payloads or the 8 KiB limit, or add counters (n13 #1145).

## Implementation Milestones

- [ ] Outbox + tests
- [ ] Adoption
- [ ] Deregistration
- [ ] Common-room drop

## Testing Plan

Acceptance tests with a publisher double that can stall per room, tokio paused time, and explicit
notifications — no LiveKit server.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/room_outbox_acceptance.rs` (stalling publisher doubles)
- `a_stalled_room_does_not_delay_another_room_s_broadcast` — ❌
- `a_newer_roster_replaces_an_unsent_one_in_a_stalled_room` — ❌
- `a_deregistered_room_s_unsent_broadcasts_are_dropped` — ❌
- `outbox_depth_and_coalesced_frames_read_on_the_room_outbox_limit` — ❌ (also needs n1's registry green)

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/common_room_supervisor.rs` (`running_room_drop_tests`)
- `dropping_a_running_common_room_stops_its_discovery_and_participant_tasks` — ❌

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) n2 (livekit-upgrade) dropped — targets livekit 0.7.47; base n10 (#1142);
  (2) the outbox works over an `OutboxPublisher` port so its tests need no LiveKit; (3) `RunningCommonRoom`'s
  `participant` became an `Option` and `disconnect` takes its fields, so the struct can have a `Drop`.
- **Shared-file note:** `session_room.rs` is also edited by n2 (#1134) and n3 (#1135).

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

- **Latest-wins** instead of a bounded FIFO: every outbox topic is a roster snapshot; delivering an older one after a newer one is never useful.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-room-outbox-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-livekit`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
