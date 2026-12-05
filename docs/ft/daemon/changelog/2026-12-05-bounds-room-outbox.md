# 2026-12-05 — One stuck LiveKit room no longer holds back other rooms' broadcasts

Roster broadcasts now drain per room instead of through one process-wide queue: a room whose publishes stall delays only itself, each room keeps only its newest unsent roster, and a room that closes or loses its connection drops what it had not sent and releases its publishers. Quitting with a common room running aborts its discovery and participant tasks and closes the room. Unsent depth and replaced rosters read on the `livekit.room_outbox` limit.
