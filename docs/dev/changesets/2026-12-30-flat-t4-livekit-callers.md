# 2026-12-30 — Screenshare takes its LiveKit room through a port

**Type:** Refactor

PR #1586 (`#flat-t4` 21) cuts the allowlist row `P240` (`tddy-screenshare` → `tddy-livekit`) without
a behaviour change.

- `tddy-screenshare/api` gains `ServingRooms::join_serving`: join the room as the participant that
  serves the bridge's RPC service, and hand back the local participant to publish tracks on.
- `tddy_livekit::serving_room::LiveKitServingRooms` implements it, and the `tddy-vnc`, `tddy-rdp`
  and `tddy-ios-emulator` wiring binaries inject it through `run_bridge`.
- `ScreenSharingStreamer::start`, which no caller uses, takes its `RoomOptions` from the caller.

## Decisions

- The port sits in `tddy-screenshare/api` (the consumer's interface) and `tddy-livekit` implements it.
  Rejected: `tddy-livekit/api`, which the plan named. Deep modules that may not name LiveKit depend on
  that api, and the port needs the `livekit` SDK's `LocalParticipant`. The bridge runs in the bridge
  binaries, not the daemon, so they inject it.
- `P117` (`tddy-daemon-livekit` → `tddy-livekit`) is not cut and its row is restored unchanged.
  `tddy-daemon-livekit` is a LiveKit integration throughout: room joins and supervision, RPC clients
  and factories, broadcast publishing, room metadata and rosters, participant metadata, token minting
  and chunk limits, and it re-exports `LiveKitRoomConnector`. Each needs its own port over the SDK's
  types: far larger than the plan.

Durable reference:
[`client-and-bridge.md`](../../../packages/tddy-screenshare/docs/client-and-bridge.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
