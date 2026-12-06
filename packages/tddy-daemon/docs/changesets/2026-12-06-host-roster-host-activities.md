# 2026-12-06 — A session's hosts roster emits watchable `host` activities

**Type:** Feature

The eighth node of the `#host-roster` streak ([#1127](https://github.com/uppin/tddy-coder/pull/1127)):
the wiring this composition root exists for — construction and spawn only.

- **`host_roster_wiring.rs`** — `HostRosterWiring` gains the `session_notification_bus` (the same
  bus `open_shared` assembled for the wake trigger and the stream subscriber); `wire_host_roster`
  builds `ConfiguredSessionOwners` from `DaemonConfig`'s live users map (`os_users_of` snapshots
  per lookup, so an enrolment made while the daemon runs is answered) and the sessions-base
  resolver, constructs `HostActivityPublisher::new(roster, task_registry, bus, owners)` and spawns
  it beside the roster poller, on the same runtime context the poller's tick runs on.
- **`runtime/mount_host.rs`** — the one line passing the shared bus into the wiring.

No port implementation, no adapter, no session state: the owner resolution is the roster crate's
`ConfiguredSessionOwners`, the publisher is the roster crate's loop, and the daemon only connects
them. `packages/tddy-daemon/docs/code-issues/oversized-file-host-roster-wiring.md` (563 → 597
production lines) and `oversized-file-mount-host.md` (499 → 500) carry the file-length findings
with their proposed splits — deferred by operator instruction.
