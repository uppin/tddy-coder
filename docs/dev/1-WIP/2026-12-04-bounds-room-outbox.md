# Changeset: one stuck LiveKit room no longer holds back every other room's broadcasts

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate (tddy-daemon-livekit), concurrency: per-room drains, latest-wins coalescing, deregistration races; publisher doubles with paused time
**Streak**: `#bounds` 12/14 — `feature/bounds/room-outbox`

## Initial Discovery

[2026-12-04-bounds-room-outbox-initial-discovery.md](./2026-12-04-bounds-room-outbox-initial-discovery.md) — Exploration 4 § Gap 1 (outbox row, session rooms never rejoin, Desktop quit) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md` | **⚠ DURING.** The outbox is a new module `room_outbox.rs`; `session_room.rs` changes are the deregistration call only. Shared-file conflict with standalone n3/n4 (whichever merges second rebases). |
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

- `tddy_daemon_livekit::room_outbox::{RoomOutbox, OutboxSlot}` — per-room drains, latest-wins slots, deregistration.
- `RoomBroadcast`'s use of it; session-room deregistration on close / connection loss.
- `impl Drop for RunningCommonRoom`.
- Limit `livekit.room_outbox` (`Queue`; depth = unsent slots, dropped = coalesced frames), labelled by room kind.

## Boundaries

- No rejoin of session rooms; no publisher change (n11); no counters (n14).

## Placement

**Streak:** `#bounds` — n12 of 14
**Unit:** stack `limits` — position 7 of 9 (n1 · n2 · n8 · n9 · n10 · n11 · **n12** · n13 · n14)
**Base:** `feature/bounds/livekit-publisher` (n11)
**Why stacked:** registers an n1 limit; written against n2's 0.12.2. Above n8–n11 for line order only (no dependency on n11: the drain uses the existing `BroadcastPublisher`).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` limits | `LimitRegistry`, `LimitHandle`, `InFlight` | the outbox registers its limit | change the registry, its kinds or `LimitReading` |
| `n2` livekit-upgrade | the workspace on livekit 0.12.2 | room/participant types as of 0.12 | bump or pin any livekit crate, or patch the SDK |

## Draft PR contract

First push: `RoomOutbox` / `OutboxSlot` with `// TODO(room-outbox): implement`, `RoomBroadcast` holding an
outbox handle, an empty `Drop for RunningCommonRoom`, and the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 and n2 are green.
**Concurrent with:** n8, n9, n10, n11
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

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

## Implementation Milestones

- [ ] Outbox + tests
- [ ] Adoption
- [ ] Deregistration
- [ ] Common-room drop

## Testing Plan

Acceptance tests with a publisher double that can stall per room, tokio paused time, and explicit
notifications — no LiveKit server.

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/room_outbox_acceptance.rs`
- `a_stalled_room_does_not_delay_another_room_s_broadcast`
- `a_newer_roster_replaces_an_unsent_one_in_a_stalled_room`
- `a_deregistered_room_s_unsent_broadcasts_are_dropped_and_its_publishers_released`
- `outbox_depth_and_coalesced_frames_read_on_the_room_outbox_limit`

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/common_room_supervisor.rs` (unit)
- `dropping_a_running_common_room_stops_its_discovery_and_participant_tasks`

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

- **Latest-wins** instead of a bounded FIFO: every outbox topic is a roster snapshot; delivering an older one after a newer one is never useful.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-room-outbox-initial-discovery.md`)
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
