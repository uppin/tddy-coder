# 2026-12-29 — The common room rejoins itself after a mobile wake

**Type:** Bugfix

A phone that slept killed the common room's WebSocket/ICE; LiveKit's `Disconnected` is
terminal, and `useCommonRoom` only ever joined once, so the dashboard sat on "Not connected
to `<host>` — LiveKit disconnected (reason=unknown)" until a manual reload. The hook now
rejoins with a fresh token and a new `Room`: on the room's own `Disconnected` and after a
failed join it retries with backoff (1 s doubling to 30 s), and on `visibilitychange`,
`pageshow` or `online` it rejoins immediately, since frozen mobile timers may never have
run the backoff. `useObservedCommonRoomStatus` clears the disconnect error on
`Reconnected`/connected, so the host gate lifts as soon as the room is back. Covered by
`useCommonRoom.test.tsx` (rejoin on visibility return, rejoin on `online`, error cleared
on reconnect).
