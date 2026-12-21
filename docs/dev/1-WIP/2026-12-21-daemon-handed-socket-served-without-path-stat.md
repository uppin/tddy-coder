# Changeset: a handed-over per-user socket is served without stat-ing its path

**Date**: 2026-12-21
**Status**: 🚧 In Progress
**Type**: Bug fix
**Snapshot mode:** full

## Affected packages

- `tddy-daemon-kernel`: `agent_tool_sockets.rs` (`BoundServer`, `ensure_bound_blocking_on`, `stop_serving_on`)

## Summary

On a supervised Linux host (radxa-cm5-io, after #1286) every session start of `mantas` failed with
`stat the bound socket: Permission denied (os error 13)`. #1286 got the supervisor's socket adopted.
Then `ensure_bound_blocking_on` stat-ed the socket's path to record its `(dev, ino)`, and the daemon's
account (`tddy`) cannot search the user's `0700` directory. A second session hit the same EACCES in
the "still intact" check, dropped the server, and, because the inherited slot was already taken, was
refused "gone or no longer accepting" for the rest of the daemon's life. This happened twice within
one start, because a start calls `ensure_bound` for both the host-session registration and the
agent-tool socket.

## Technical changes

- `BoundServer.identity` + `bound_here` → `file: ServedFile`:
  - `BoundHere { identity }`: a socket this daemon bound. It stays intact while `(dev, ino)` at its
    path is the one it bound, and it is removed on `stop_serving` only then. The check is unchanged.
  - `Handed`: a socket `tddy-supervisor` made, in a directory this daemon may not search. It is never
    stat-ed: it stays intact while its serve task is alive, and it is never removed here.
- `stop_serving_on` stats only `BoundHere` files.

## Audit: other daemon-side stats of the per-user socket path or directory

- `HostSessionSockets::ensure_bound` (`tddy-agent-launch/src/host_session_socket.rs`) stats its own
  `host-session` socket, but only when the daemon binds it itself (unsupervised). A binary daemon
  serves the host-session service on the merged per-user socket (`with_host_sessions_merged(true)`),
  which delegates to `AgentToolSockets::ensure_bound`. Not affected.
- `owner_socket::vet_on` already falls back to `fstat` on EACCES (#1286). `clear_stale_socket_on` and
  `ensure_dir_on` run only on the daemon's own binds. Not affected.
- `ensure_bound`'s callers (`cli_agent_steps`, `svc_start_claude_cli_session`, `coding_agent_wiring`,
  `svc_resolve_tddy_tools_path`, `svc_terminal_ports`) only pass the path on in the environment. No
  stat.

## Acceptance

- [ ] A supervised daemon that may not stat the handed socket's path serves it on the first session
      (fake fs, all platforms; real `0700` dir + `setfsuid`, root-only Linux).
- [ ] …and on a second session of the same user (both as above).
- [ ] A socket this daemon bound whose file was removed is bound afresh (path check kept strict).
