# PRD: Supervisor-Brokered PTY Spawn, As-User Tmux Pane Env, and Per-User Agent Binary Resolution

**Status**: Draft (`1-WIP`)
**Date**: 2026-12-15
**Product Area**: `supervisor`
**Related Changeset**: [2026-12-15-supervised-rpi5-supervised-pty-spawn.md](../../../dev/1-WIP/2026-12-15-supervised-rpi5-supervised-pty-spawn.md)
**Streak**: `#supervised-rpi5` (`5/5`)

## Problem

On a default fresh supervised install (`sudo ./install --systemd`: `tddy-supervisor` as root, `tddy-daemon` as unprivileged `tddy`, mapped user `mantas`), interactive CLI agent sessions (`claude-cli`, `cursor-cli`, `codex-cli`, `opencode-cli`) and user terminals/tmux tabs cannot start for three reasons:

1. **No cross-user PTY spawning under an unprivileged daemon**: `packages/tddy-terminal-rpc/src/pty_runtime.rs:179` checks `plan_privilege_change_from` and refuses with `CannotBecomeUser` whenever `daemon_user != session_user`, because `tddy` cannot run `setpriv` to become `mantas` and `tddy-supervisor` has no PTY-spawning RPC.
2. **Tmux pane environment file creation calls `libc::chown` as `tddy`**: `packages/tddy-cli-sessions/src/tmux/pane_env.rs:159` creates the `0600` pane env file as `tddy` and calls `libc::chown(path, mantas_uid, mantas_gid)`, which fails with `EPERM` when `tddy` is unprivileged.
3. **Host coding agent binary resolution searches `tddy`'s home instead of `os_user`'s home**: `packages/tddy-agent-launch/src/host_coding_agents.rs:84-99` resolves agent binaries (`claude`, `codex`, `cursor`, `opencode`) against `DaemonToolHost` (`tddy`'s `$HOME/.local/bin` = `/var/lib/tddy/.local/bin` and in-process `stat`), failing to find binaries installed under `mantas`'s `$HOME/.local/bin` or `spawn_path_extra`.

## Goals

- Add a `SpawnPty` RPC to `tddy-supervisor` that opens a PTY pair with the requested window size, drops privileges to the policy-mapped `os_user`, attaches the slave as the child's controlling terminal (`TIOCSCTTY`), hands the PTY master fd back to the caller over a validated caller-owned Unix socket via `SCM_RIGHTS`, and tracks the spawned session in `Supervisor.sessions` (`SessionStatus`, `StopSession`, `SignalSession`).
- Allow `tddy-pty` to adopt an already-spawned `(pid, OwnedFd, exit_future, stop_hook)` into its existing `PtyRegistry` / `TaskChannel` / reader+writer+resize pipeline without coupling `tddy-pty` to `tddy-supervisor`.
- Route cross-user PTY spawns in `CliSessionManager` through `tddy-spawn`'s `SupervisorPtyBroker` when supervised and `os_user != daemon_user`.
- Write tmux `pane_env` files as `os_user` (over `OsUserShell` stdin, mode `0600` owned by `os_user`, env values never on argv) when supervised and `os_user != daemon_user`.
- Resolve coding agent binaries in `os_user`'s environment (`$HOME/.local/bin` + `spawn_path_extra` + `PATH`) via `OsUserShell` (`command -v`) when supervised and `os_user != daemon_user`.

## Non-Goals

- Adding user-writable `~/.local/bin` directories to root's `supervisor.yaml` `exec_roots` (the supervisor launches `/bin/sh -c 'exec "$@"' sh <argv...>` under existing `/bin/sh` `exec_roots`, so root never trusts user-owned paths).
- Changing same-user / unsupervised `portable_pty` spawning or `setpriv` root-daemon behavior.
- Implementing cgroup scopes for supervised spawns or rootless sandbox user-uid mapping (tracked in separate `docs/dev/todo/` items).

## Requirements

1. **`tddy-supervisor` `SpawnPty` RPC + `SCM_RIGHTS` handover**:
   - Proto adds `rpc SpawnPty (SpawnPtyRequest) returns (SpawnedProcess);` with `os_user`, `tool_path`, `args`, `env`, `working_dir`, `pty_socket`, `rows`, `cols`, and optional `scope`.
   - Security gates: `Authorizer::authorize` (peer `SO_PEERCRED`), `resolve_spawn` (`exec_roots`, `mapped_users`, `EnvironmentBase::Exactly`, `working_dir` after privilege drop, optional `scope`), and `connect_to_callers_socket(pty_socket, caller_uid)` (`plain_absolute_path` + `lstat` non-symlink owned by `caller_uid` + `SO_PEERCRED`) **before** opening any PTY or forking.
   - PTY setup: `openpty` with `winsize { ws_row: rows, ws_col: cols }`, `fchown` slave to target `uid:gid` (when dropping privileges) and `0600`, `setsid` + `TIOCSCTTY` + `dup2(slave, 0/1/2)` in child `pre_exec`, master `OwnedFd` sent to caller over `pty_socket` via `sendmsg` (`SCM_RIGHTS`), session recorded in `Supervisor.sessions`.
2. **`tddy-pty` adopted master**:
   - `AdoptedPtyMaster` wraps an `OwnedFd` and implements `portable_pty::MasterPty` (`resize` via `TIOCSWINSZ`, `get_size` via `TIOCGWINSZ`, `try_clone_reader`, `take_writer`, `as_raw_fd`).
   - `PtyRuntime::adopt_with_exit_hook` registers the adopted PTY task in `TaskRegistry` and `PtyRegistry`, pumps stdin/stdout identically to `PtyRuntime::spawn_with_exit_hook`, forwards cancel/stop to the caller's stop hook, and runs `exit_hook` before deregistering.
3. **`tddy-spawn::supervisor_pty` & `tddy-cli-sessions`**:
   - `SupervisorPtyBroker::spawn_pty(...)` binds a private caller-owned socket, calls `SupervisorClient::spawn_pty` with `/bin/sh -c 'exec "$@"' sh <argv...>`, receives the master `OwnedFd` via `recvmsg` (`SCM_RIGHTS`), and returns `(pid, OwnedFd, exit_future, stop_hook)`.
   - `CliSessionManager` routes cross-user PTY spawns through `SupervisorPtyBroker` + `PtyRuntime::adopt_with_exit_hook` when supervised and `os_user != daemon_user`.
   - `tmux/pane_env.rs` writes the `0600` pane env file as `os_user` via `OsUserShell` (passing file contents over stdin so secrets never appear on argv or in `ps`) when supervised and `os_user != daemon_user`.
4. **`tddy-agent-launch` per-user agent binary resolution**:
   - `HostCodingAgents::resolve_for_user` resolves daemon-owned deps (`tddy-tools`) on the daemon host and resolves the agent binary inside `os_user`'s environment (`command -v` via `OsUserShell` with `<home>/.local/bin` + `spawn_path_extra` + `PATH`) when supervised and `os_user != daemon_user`, failing fast with `SpecLaunchError::Tool(ToolError::Unresolvable)` when absent.

## Acceptance Criteria

- A real `tddy-supervisor` process serving `SpawnPty` hands back a live PTY master `OwnedFd` over `SCM_RIGHTS`: writing to the master reaches the child's stdin, child output arrives on the master, `TIOCSWINSZ` resize updates the child's terminal size, `SessionStatus` reports exit code when the child exits, and a `pty_socket` that fails ownership/symlink checks is denied without spawning.
- `tddy_pty::PtyRuntime::adopt_with_exit_hook` drives an adopted PTY master fd through `TaskChannel` and `PtyRegistry`, pumping stdin/stdout, handling resize, and reporting terminal exit status.
- `tmux/pane_env` creates a `0600` env file via `RemoteShell` stdin without calling `libc::chown` and without placing any env value in shell arguments.
- `HostCodingAgents::resolve_for_user` resolves an agent binary installed under `os_user`'s `$HOME/.local/bin` via `RemoteShell` even when absent from the daemon's own `PATH` and `$HOME`, and returns `ToolError::Unresolvable` when missing.
