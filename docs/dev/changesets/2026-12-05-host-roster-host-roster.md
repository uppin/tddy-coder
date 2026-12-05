# 2026-12-05 — A session keeps a hosts roster — its own and its children's hosts plus manual ones — with live state and free disk

The fourth node of the `#host-roster` streak ([#1123](https://github.com/uppin/tddy-coder/pull/1123)):
every session keeps a roster of the hosts it works with.

- **tddy-host-roster** (new crate) — the roster record (`host-roster.yaml` in the session
  dir: manual entries and removed ids, unknown keys kept), automatic derivation from the
  sessions dir (own host, `orchestrator_session_id` children, work-queue items' sessions),
  the live view (reachability, lifecycle state, the running lifecycle task by `host` label,
  free disk) and the poller (30 s, 5 s while a lifecycle task runs, disk at most every
  5 min). See `packages/tddy-host-roster/docs/changesets/2026-12-05-host-roster-host-roster.md`.
- **tddy-host-service** — the `HostRosterPort` the service serves the roster RPCs through,
  the four roster handlers routed to the daemon holding the session, and `GetHostDisk`
  answered from the serving daemon's data-dir filesystem. `tddy-worktree-service` is a
  workspace-internal dependency so the disk measurement is the roster's own. See
  `packages/tddy-host-service/docs/changesets/2026-12-05-host-roster-host-roster.md`.
- **tddy-service** — `host.proto`: `ListHostRoster`, `WatchHostRoster`, `AddRosterHost`,
  `RemoveRosterHost`, `GetHostDisk`; the generated `host_pb.ts` in `tddy-client-web` and
  `tddy-rust-typescript-tests` regenerated.
- **tddy-daemon** — wiring: `wire_host_roster` mounts the roster (directory over known and
  derived hosts, lifecycle resolver mirroring `wire_coder`, remote shells for disk probes,
  peer `GetHostDisk` over the common room) and spawns its poller. See
  `packages/tddy-daemon/docs/changesets/2026-12-05-host-roster-host-roster.md`.

Decisions worth finding later: a removed automatic entry never returns on its own (a
manual add of the same id is the only way back, and reads as manual); the whole roster
travels in every watch event (rosters are a handful of rows, no diff protocol); the peer
`GetHostDisk` forward carries no session token — the common-room forward attests the
caller daemon, not the person — so a token-requiring peer's refusal is the roster's
unreachable reason for that daemon's disk. The streak's successors consume this surface:
n5 (roster surface), n8 (activities on the poller), n9 (host tools), n10 (roster UI).
