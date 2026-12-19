# 2026-12-19 — Supervised PTY spawn client (`spawn_pty_via_supervisor`)
**Type:** Feature

`supervisor_pty.rs` is the daemon side of the supervisor's `SpawnPty` RPC. `spawn_pty_via_supervisor` binds a private handover socket in an owner-only temp directory, wraps the requested argv with `wrap_argv_for_sh_exec` (`/bin/sh -c 'exec "$@"'`, verbatim through spaces and quotes, so `tool_path` stays `/bin/sh` inside root's `exec_roots`), calls `SupervisorClient::spawn_pty`, and receives the master `OwnedFd` via `SCM_RIGHTS`. It returns `SupervisedPtySpawn { pid, master_fd, supervisor_socket }`; `wait_for_supervised_pty_exit` polls `SessionStatus` (the supervisor reaps the child) and `stop_supervised_pty` issues `StopSession`. The handover socket and directory are removed once the accepted connection carries the fd. `SpawnBackendChoice` (`supervisor_client.rs`: `ForkedWorker` vs `Supervisor { socket_path }`) names which backend a manager spawns through.

Scoped suite `./test -p tddy-spawn`: 128 passed, 0 failed.
