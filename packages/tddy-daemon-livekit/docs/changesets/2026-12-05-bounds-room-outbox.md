# 2026-12-05 — One stuck LiveKit room no longer holds back other rooms' broadcasts

**Type:** Fix · PR [#1143](https://github.com/uppin/tddy-coder/pull/1143) (`#bounds` 11/13, stack `limits`)

`RoomOutbox` replaces the process-wide unbounded `QueuedBroadcast` channel: one drain task per
room, and per room a single slot holding the latest unsent roster frame — a newer roster replaces
an older unsent one and counts as dropped on the `livekit.room_outbox` (`Queue`) limit from
`tddy-limits` (#bounds n1, #1131), whose depth is the number of rooms holding an unsent frame.
`RoomBroadcast::publish` offers into the room's slot and returns at once. A session room that
closes (`close`, `close_for_worktree`) or whose serving task notices its connection ended
deregisters, dropping its unsent frame and releasing its publishers; a publish already in flight
completes first. Dropping a `RunningCommonRoom` without `disconnect` sets its shutdown flag,
aborts its discovery and participant tasks, and closes the discovery room on the current runtime.
Session rooms still do not rejoin, topics and payloads are unchanged, and no counters were added.

Validation: `./test -p tddy-daemon-livekit` against the LiveKit testkit server — 223 passed,
0 failed (113 lib tests including the running-room drop test; `room_outbox_acceptance` 4/4:
stalled-room isolation, latest-wins coalescing, deregistration, limit depth/dropped). Scoped
clippy `--no-deps -- -D warnings` clean; `cargo fmt --all --check` clean. File lengths:
`session_room.rs` held at 2,657 production lines (deregistration wiring offset by deleting
`QueuedBroadcast`); `common_room_supervisor.rs` 537 → 578 for the `Drop` impl — both refactors
deferred to the #bounds sweep node (operator 2026-12-05) and recorded in
`packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md` and
`packages/tddy-daemon-livekit/docs/code-issues/oversized-file-common-room-supervisor.md`.

Cross-package account: [docs/dev/changesets/2026-12-05-bounds-room-outbox.md](../../../../docs/dev/changesets/2026-12-05-bounds-room-outbox.md).
Daemon changelog: [2026-12-05-bounds-room-outbox.md](../../../../docs/ft/daemon/changelog/2026-12-05-bounds-room-outbox.md).
