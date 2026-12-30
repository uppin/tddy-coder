# 2026-12-30 — The supervisor's client behind an api and a port

**Type:** Refactor

PR #1596 (`#flat-t4` 30) cuts the allowlist rows `P311` (`tddy-session-lifecycle` → `tddy-supervisor`)
and `P345` (`tddy-spawn` → `tddy-supervisor`).

- `tddy-supervisor/api` holds the spawn requests, the session and streamed-spawn values, the error, the
  handover names and two ports, `Supervisors` and `SupervisorCalls`. `SocketSupervisors` implements them.
- `tddy-daemon` installs `SocketSupervisors` into `tddy-spawn`'s `supervisors_slot`, in the runtime
  context the daemon and the desktop both build. With nothing installed a supervised operation fails,
  naming the socket and the missing install, and nothing is spawned locally.
- The spawn tests that need a real supervisor run in `tddy-spawn/whole/wiring-tests`.
- A streamed spawn refuses a tool path that is not UTF-8, and a streamed event with nothing set is not
  forwarded (it still counts for the progress deadline).

## Decisions

- The protobuf decoding and the `SCM_RIGHTS` receive stay in the adapter (`receive_pty_master` on the
  port). No proto contract part, and no second unsafe `recvmsg`.
- The implementation arrives by a process slot, not a parameter: `connect_supervisor` is reached from
  eight other crates.
- `P65` (`tddy-cli-sessions` → `tddy-spawn`) is left to the node that gives the supervised PTY a port in
  `tddy-spawn`'s api; its row is unchanged.
- `os_user_shell_through_a_supervisor` returns early unless the process is root, so its green run proves
  nothing without root. Open PR #1564 changes that; whichever lands second carries its edit to the moved
  file.

Durable reference: [`architecture.md`](../../../packages/tddy-supervisor/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
