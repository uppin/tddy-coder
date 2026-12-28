# 2026-12-28 — The activity publisher publishes through a port, and its event vocabulary got its own module

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)), two changes in one PR:

- `HostActivityPublisher` publishes through the session-activity `api`'s
  `NotificationPublisher<SessionNotification>` port instead of holding the notification bus, and
  `ConfiguredSessionOwners` reads labels through its `SessionLabels` port instead of calling the
  label rule directly — the daemon's wiring links the bus and the shared rule behind the ports,
  exactly as they were read before. The tests that need the real bus moved to
  `whole/wiring-tests` (a wiring-tests-only part; a deep module may not name another deep
  module's implementation, even in tests): `tests/host_activity_publisher_acceptance.rs` and
  `tests/session_owners.rs`, assertions unchanged.
- The event vocabulary (`HostRef`, `HostEvent`, `host_event_text`, `host_activity`,
  `UnreachableDebounce`, `diff_roster_views` and the diff helpers) moved from `activity.rs` to
  `activity/events.rs` by the restructuring engine — the file-length gate's split (610 → 228
  production lines; `events.rs` 397), closing the `oversized-file-activity` record.
