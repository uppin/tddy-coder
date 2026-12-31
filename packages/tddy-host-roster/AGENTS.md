# tddy-host-roster — a session's hosts roster

## Mission

Keeps which hosts a session works with and builds their live view. It reads lifecycle state, tasks and
disk through ports; it never starts, stops or reschedules a host.

## Toolchain

Rust workspace crate. Tests are tempdir- and fake-based with a manual clock — no wall clock, no sleeps,
no network.

## Key Dependencies

- `tddy-host-service` — the lifecycle port and the `HostRosterPort` this crate implements.
- `tddy-task` — the running lifecycle task, by `host` label.
- `tddy_changeset::api` — session metadata, changesets, work queues.
- `tddy-remote-shell` — `df` over an SSH / Coder host's shell.
- `tddy-host-roster:api` (`api/`) — the values and the two ports callers name; `tddy-host-roster-scripts`
  (`scripts/`) — the keys and hashes of launch scripts, the shim, the examples.

## Architecture

- `model` — entries, origins, the live view; `store` — `host-roster.yaml` (single writer per session dir).
- `ports` — what the roster reads through; `session_source` — automatic entries from the sessions dir.
- `roster` — `HostRoster`; `poller` — cadences; `disk` — disk probes; `port_adapter` — `RosterPort`.
