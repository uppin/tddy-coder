# 2026-12-05 — A session keeps a hosts roster — its own and its children's hosts plus manual ones — with live state and free disk

**Type:** Feature

The fourth node of the `#host-roster` streak ([#1123](https://github.com/uppin/tddy-coder/pull/1123)).

- **Roster port** (`src/host_roster_port.rs`) — `RosterCaller` (the signed-in person and
  the OS user their sessions belong to), the `HostRosterPort` trait (`list`, `watch`,
  `add`, `remove` in proto types), and `NoHostRoster`, whose every call is refused with
  `FAILED_PRECONDITION` until the daemon wires a roster.
- **RPCs** (`src/service/host_roster.rs`, `host.proto`) — `ListHostRoster`,
  `WatchHostRoster`, `AddRosterHost`, `RemoveRosterHost`, routed to the daemon holding
  the session before authentication; served through the port with the caller's subject
  and OS user. `GetHostDisk` is routed to the daemon it names and answered from that
  daemon's data-dir filesystem through `tddy-worktree-service`'s `df -Pk` measurement
  (a workspace-internal dependency added for this node, so a daemon's own disk reads the
  same way the roster reads every other host's).
- **Builder** — `HostServiceImpl::with_host_roster` installs the port; the default stays
  `NoHostRoster`.

Tests: `tests/host_roster_rpc_acceptance.rs` (the port is a recording fake; the roster
itself is `tddy-host-roster`'s to test), including the unauthenticated-token refusal and
this daemon's free/total disk. Pre-existing code-issue records in this package name
symbols this change did not touch and are unchanged.
