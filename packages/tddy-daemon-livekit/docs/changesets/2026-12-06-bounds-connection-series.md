# 2026-12-06 — LiveKit connection churn is counted

**Type:** Feature

`connection_counters` adds `reconnect_phase_of` (the SDK's `Reconnecting`/`Reconnected`/
`Disconnected` events map to their phases) and `OpenRooms`/`OpenRoom` — the daemon's one open-rooms
counter, shared by every LiveKit surface, holding `tddy_livekit_rooms_connected`. The discovery
loop counts the common room's reconnect phases, joins and `set_metadata` timeouts; the RPC
participant counts its joins, serves its roster instrumented under the `livekit` listener and holds
an open-room slot while its connection lasts; the session rooms count failed publishes by topic
(`worktree.activity`, `session.activity`) and hold one open-room slot each while hosted.
