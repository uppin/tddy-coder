# PRD: Supervisor Relayed Shell I/O, Stderr Socket, and Per-User PATH

**Status**: Draft (`1-WIP`)
**Date**: 2026-12-15
**Product Area**: `supervisor`
**Related Changeset**: [2026-12-15-supervised-rpi5-relayed-shell-io.md](../../../dev/1-WIP/2026-12-15-supervised-rpi5-relayed-shell-io.md)
**Streak**: `#supervised-rpi5` (`1/5`)

## Problem

On a supervised host (`tddy-supervisor` running as root, `tddy-daemon` running as unprivileged `tddy`, mapped session owner `mantas`), the daemon routes short-lived as-user commands (`ssh-add`, `gh`, `git`, `cat`, `tmux`, `tddy-tools list-models`) through `OsUserShell` and `BackendUserRunner`, which delegate cross-user spawns to `tddy-supervisor`'s `SpawnRelayed` RPC. Today three transport defects break every caller that relies on `SpawnRelayed`:

1. **Half-closing stdin kills the child**: `tddy-supervisor`'s relay immediately calls `stop_session` (`SIGTERM`) when the caller closes its write side (`SHUT_WR`). Any command that reads stdin to EOF before doing its work — most critically `tddy-ssh-key` piping a passphrase into `ssh-add` via `tddy-askpass` — is terminated before it can finish.
2. **Child stderr is dropped instead of relayed**: `SpawnRelayed` logs child stderr into the supervisor's own journal instead of returning it to the caller, and `UserRunOutput` has no `stderr` field (dropping stderr even on same-user local spawns). Callers that parse stderr (`gh auth status`, `ssh-add` wrong-passphrase retry, `cat` missing-file classification, `tmux` no-server detection) receive empty stderr and misclassify normal conditions as failures.
3. **Relayed `OsUserShell` commands run with `PATH` unset**: `SpawnKind::Relayed` starts from `EnvironmentBase::Exactly`, and `OsUserShell::relayed_env` sends only `HOME` (plus optional `SSH_AUTH_SOCK`). Commands invoked by bare name or shell scripts that spawn user-local tools (`tddy-tools list-models`, `ssh-add`, `git`) fail with command-not-found.
4. **Cross-user `OsUserShell` under a supervisor refuses with `CannotBecomeUser` before ever dialling the supervisor**: `OsUserShell::runs_locally` (`packages/tddy-spawn/src/os_user_shell.rs:445`) calls `plan_privilege_change(target)` and returns `Err(CannotBecomeUser)` whenever the daemon is unprivileged (`tddy`) and `os_user` is someone else (`mantas`) — aborting every supervised `OsUserShell` and `BackendUserRunner` call before `exec_relayed` is ever reached.

## Goals

- Allow callers of `SpawnRelayed` to half-close stdin (`SHUT_WR`) so the child receives EOF on stdin and runs to completion while stdout and stderr continue streaming; still stop the child promptly if the caller disconnects completely (closes both ends).
- Add an optional `stderr_socket` path to `SpawnRelayedRequest` (validated with the same `lstat` + `SO_PEERCRED` caller-ownership gate as `relay_socket`) so callers that need stderr receive it cleanly separated from stdout, while callers that omit `stderr_socket` (e.g., ACP stdio relays) keep today's log-stderr behavior unchanged.
- Populate `OsUserShell` relayed commands with the target OS user's standard `PATH` (including `~/.local/bin` and `~/.tddy/config.yaml` `spawn_path_extra` when readable), relay `stderr` into `ExecOutput.stderr` and `StreamedExec.stderr`, and expose `UserRunOutput.stderr` from `BackendUserRunner`.

## Non-Goals

- Changing how `tddy-host-service` or `tddy-cli-sessions` interpret exit statuses or stderr (owned by `#supervised-rpi5 2/5`).
- Brokering ssh-agent socket discovery (`#supervised-rpi5 3/5`), git worktree operations (`#supervised-rpi5 4/5`), or interactive PTY sessions (`#supervised-rpi5 5/5`).
- Changing `SpawnRelayed`'s `exec_roots`, `mapped_users`, or `EnvironmentBase::Exactly` security gates.

## Requirements

1. **Optional `stderr_socket` on `SpawnRelayedRequest`**:
   - `supervisor.proto` adds `optional string stderr_socket = 8;` to `SpawnRelayedRequest`.
   - When `stderr_socket` is `Some(path)`, `tddy-supervisor` validates `path` via `connect_to_callers_socket(path, caller_uid)` (`plain_absolute_path` + `lstat` non-symlink owned by `caller_uid` + `SO_PEERCRED` matching `caller_uid`) **before** forking the child. A rejected `stderr_socket` returns `SupervisorError::Denied` without spawning anything.
   - When `stderr_socket` is `Some`, child stderr bytes are copied to that socket until EOF and the socket is shut down cleanly. When `None`, child stderr continues to be logged via `log_stderr`.
2. **Stdin half-close vs full caller disconnect**:
   - When the caller shuts down its write half (`SHUT_WR`) on the relay socket while keeping its read half open, the relay closes the child's stdin pipe (`drop(stdin)`) and does **not** invoke `on_caller_gone` / `stop_session`. The child runs to completion and all stdout/stderr bytes reach the caller.
   - When the caller closes the whole relay socket (`drop(stream)` / crash), the relay detects peer hangup and invokes `on_caller_gone` / `stop_session` within the existing deadline.
3. **`OsUserShell` and `BackendUserRunner` stderr + `PATH`**:
   - `OsUserShell::relayed_env` includes `PATH` derived from the target OS user's home (`~/.local/bin`, any configured `spawn_path_extra`, and standard POSIX system directories `/usr/local/bin:/usr/bin:/bin`).
   - `OsUserShell::exec_relayed` binds a private `stderr_socket`, passes it in `SpawnRelayedRequest`, shuts down the stdin write half after writing `request.stdin`, drains both stdout and stderr concurrently to EOF, and returns both in `ExecOutput`.
   - `OsUserShell::streamed_relayed` binds a private `stderr_socket` and exposes the accepted stream as `StreamedExec.stderr` (replacing `tokio::io::empty()`).
   - `UserRunOutput` adds `pub stderr: Vec<u8>`, populated by `BackendUserRunner::run_as_user` on both local and supervised paths.

## Acceptance Criteria

- A relayed child that reads stdin to EOF and writes to both stdout and stderr completes cleanly when the caller half-closes stdin (`SHUT_WR`), delivering all stdout bytes on `relay_socket`, all stderr bytes on `stderr_socket`, exit code 0, and never triggering `on_caller_gone`.
- A caller that drops the relay socket completely still triggers `on_caller_gone` / child termination.
- A `SpawnRelayedRequest` naming a `stderr_socket` owned by another user, a symlink, or a relative path is refused with `SupervisorError::Denied` and spawns no process.
- `OsUserShell::exec` and `OsUserShell::streamed` over a real `tddy-supervisor` return the child's `stderr` verbatim, survive stdin `shutdown()`, and resolve standard commands via `PATH`.
- `BackendUserRunner::run_as_user` returns non-empty `UserRunOutput.stderr` on both direct and supervised runs.
