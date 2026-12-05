# 2026-12-05 — One stuck LiveKit room no longer holds back other rooms' broadcasts

**Type:** Fix · PR [#1143](https://github.com/uppin/tddy-coder/pull/1143) (`#bounds` 11/13, stack `limits`, position 6 of 8)

In `tddy-daemon-livekit`, roster broadcasts leave through a per-room `RoomOutbox` instead of one
process-wide unbounded channel drained serially: one drain per room, latest unsent frame only per
room, deregistration on close or connection loss, and a `RunningCommonRoom` drop that aborts its
tasks and closes its room. Depth and coalesced frames read on `livekit.room_outbox` (#bounds n1,
#1131 — the registry, its kinds and `LimitReading` are consumed, not changed). The contract was
planned against livekit 0.7.47 and merged onto the 0.12.2 base (#1151) with no adaptation needed:
it compiles unchanged on 0.12. Validation: `./test -p tddy-daemon-livekit` against the testkit
server — 223 passed, 0 failed. `session_room.rs` held at 2,657 production lines;
`common_room_supervisor.rs` grew 537 → 578 for the drop — both splits deferred to the #bounds
sweep node (operator 2026-12-05), recorded in the package's `docs/code-issues/`.

Per-package account: [tddy-daemon-livekit](../../../packages/tddy-daemon-livekit/docs/changesets/2026-12-05-bounds-room-outbox.md).
Daemon changelog: [2026-12-05-bounds-room-outbox.md](../../ft/daemon/changelog/2026-12-05-bounds-room-outbox.md).
