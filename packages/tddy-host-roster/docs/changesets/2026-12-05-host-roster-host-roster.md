# 2026-12-05 — A session keeps a hosts roster — its own and its children's hosts plus manual ones — with live state and free disk

**Type:** Feature

The fourth node of the `#host-roster` streak ([#1123](https://github.com/uppin/tddy-coder/pull/1123)).
This crate is new in this node.

- **Model** (`src/model.rs`) — `RosterHostKind` (daemon, SSH, Coder, VM), `RosterOrigin`
  (automatic with the sessions it came from, or manual with when it was added),
  `RosterEntry`, `RosterRecord` (the persisted manual entries and removed ids; unknown
  YAML keys are kept across a rewrite), `AutoHost`, `HostDescription`, `HostDisk`,
  `Reachability`, `RunningTaskRef`, `RosterHostView`, `RosterUpdate` (previous and
  current views, plus the host a manual add put on the roster) and `RosterError`.
- **Store** (`src/store.rs`) — `host-roster.yaml` in the session dir through the
  `tddy-fs` port, written atomically; one writer per session dir.
- **Automatic entries** (`src/session_source.rs`) — `SessionDirRosterSource` reads the
  sessions dir: the session's own host, every session whose `changeset.yaml` names it as
  `orchestrator_session_id`, and its `work-queue.yaml` items' sessions (agent host,
  codebase host, SSH/Coder target; a linked session on another daemon contributes that
  daemon). A merged entry appears once, with every session it came from.
- **Roster** (`src/roster.rs`, probe in `src/probe.rs`) — `HostRoster`: entries
  (automatic merged per host plus manual, minus removed automatic ones — a removed
  automatic entry never returns on its own, and a manual add of its id brings it back
  as manual), the live view (lifecycle through the resolver, the running lifecycle
  task from the task registry's `host` label, free disk through the disk probe; a
  stopped host keeps its last disk value and its age), refresh cadences (30 s; 5 s
  while a lifecycle task runs; disk at most every 5 min; a probe under a 15 s
  deadline) and the roster updates a change publishes. Only the caller whose sessions
  base holds the session may read or change its roster. The probe half was split into
  its own module at wrap to keep both files under the length budget; the
  restructure-engine plan for it is recorded in the PR (the engine's index could not
  warm in that session, so the move was executed directly and held against the same
  green).
- **Poller** (`src/poller.rs`) — `RosterPoller` refreshes the watched sessions on their
  cadences; a watch keeps its session on the poller.
- **Disk** (`src/disk.rs`) — `RemoteShellDiskProbe`: a daemon host through its
  `DaemonDiskSource` (its own `df`, or another daemon's `GetHostDisk`); an SSH/Coder/VM
  host by `df -Pk "$HOME"` over its remote shell. A failed probe is the host's
  unreachable reason.
- **Port** (`src/port_adapter.rs`) — `RosterPort` serves the roster to `HostService` as
  its `HostRosterPort`, in proto terms; roster errors map to `NOT_FOUND` /
  `PERMISSION_DENIED` / `INTERNAL`.

Tests: `tests/roster_entries_acceptance.rs`, `tests/roster_live_view_acceptance.rs`
(fake ports, a manual clock, a real `TaskRegistry` — no sleeps) and
`tests/session_dir_roster_source_acceptance.rs` (a real sessions dir written with
`tddy-changeset`'s own writers). 17 tests.
