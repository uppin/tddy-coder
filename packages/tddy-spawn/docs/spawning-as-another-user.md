# Spawning as another OS user

`clone_run::clone_with_progress` (behind `spawner::clone_as_user_with_env`) and `spawn_as_user` (`src/spawn_as_user.rs`, re-exported through `spawner`) start their child through
this crate's `pre_exec_stages::StagedCommand`; neither writes its own `pre_exec`. The account is
resolved with `tddy_daemon_kernel_privilege::resolve_target_account` (wrapped here as an `anyhow`
error) and the privilege change planned with `plan_privilege_change` before any fork, so a non-root
process asked for another user fails with `CannotBecomeUser` — for a clone, before the destination is
created. The mechanism, the log lines and its edge cases are documented in
[daemon-kernel.md § `privilege` and the run-as-user machinery](../../tddy-daemon-kernel/docs/daemon-kernel.md#privilege-and-the-run-as-user-machinerystarting-a-child-as-another-os-user).

- The watcher labels are `clone <destination>` and `session <session_id>`.
- A clone returns early, without a child, when the destination exists. How it runs, reports progress and
  stops: [clone-run.md](clone-run.md).
- Extra clone environment (`GIT_SSH_COMMAND`, `TDDY_*`) travels in the child's own environment; the
  privilege drop does not touch it.
- `SessionChildPlan` keeps the kernel `TargetAccount`: the forking backend plans its privilege change
  from it, and the session's files are chowned to it.

`tests/pre_exec_safety.rs` fails if `set_var(` or `initgroups(` appears in `spawner.rs` or
`spawn_as_user.rs`, or if either stops naming `StagedCommand`. `tests/clone_privilege_acceptance.rs`
asks for a clone as `root` from the unprivileged test process.

## `OsUserShell` over the supervisor

An unprivileged daemon (`tddy`) running a command as another OS user cannot change privilege itself,
so `OsUserShell` relays through `tddy-supervisor`'s `SpawnRelayed` whenever the target user differs
from the daemon's own — this decision happens before any socket is dialled, and a relayed command is
never attempted locally. The relayed environment carries the target user's `PATH`
(`~/.local/bin`, configured `spawn_path_extra`, then `/usr/local/bin:/usr/bin:/bin`) alongside
`HOME` and the agent socket. `exec_relayed` binds a second private socket for the child's stderr,
shuts down its stdin write half after writing the request stdin, and returns both streams in
`ExecOutput`; `streamed_relayed` exposes the accepted stderr stream as `StreamedExec.stderr`.
`BackendUserRunner::run_as_user` surfaces the same bytes as `UserRunOutput.stderr` on both paths.

## The interface

`tddy-spawn/api` (`tddy_spawn_api`) holds three ports and the values a run yields.
`user_processes::UserProcesses` runs a program as an OS user (`run_blocking`, `start_output_as_user`,
`run_output_as_user`, `run_capture_as_user`); `run_output_as_user` keeps three outcomes apart: the
refusal (`UserRunRefused::CannotBecomeUser` or `NotPrepared`), and in `CaptureAsUser` a program that
did not start or ran to its end. `user_shells::UserShells` opens an OS user's `RemoteShell`.
`user_terminals::UserTerminals` (Unix) opens a terminal as an OS user this process may not become
(`open`, `wait_for_exit`, `stop`, and `supervisor_socket`, which callers signal through). A run or a
terminal that cannot happen is an error, never one as the daemon's own user. `BackendUserRunner`
implements the first two and `supervisor_pty::SupervisorTerminals` the third; which backend runs a
program stays in `tddy-spawn`. A caller that may not depend on `tddy-spawn` takes a port and is handed
the implementation by the daemon or its session host.

`session_spawn::SessionSpawner` starts the process of a session: one `SessionSpawnRequest` (OS user,
tool, repository, LiveKit credentials, `SpawnOptions`), answered with a `SpawnResult` once the process
has outlived the startup watch. `BackendSessionSpawner` (`src/session_spawner.rs`) implements it: a
supervised daemon goes through `tddy-supervisor`, an unsupervised one through the forked worker, or
from its own process without one, on the blocking pool. Both are bounded by
`spawn_worker_request_timeout`; `SessionSpawnError::TimedOut` names `tddy-supervisor` when it was the
one asked. Nothing falls back to another backend. Telegram starts use the port; dashboard starts and
resumes pick the backend in `tddy-agent-launch`. Tests: `tests/backend_session_spawner.rs` and
`tests/backend_session_spawner_supervised.rs`.

`OsUserShell::new(os_user, backend, fs)` and `BackendUserRunner::new(backend, fs)` take the filesystem
port (`Arc<dyn tddy_fs_contract::Fs>`; `tddy_fs::DiskFs` in production). The shell binds its private
relay sockets (`os_user_shell/relay_socket.rs`) and reads the user's `spawn_path_extra` through it.
Tests: `packages/tddy-spawn/tests/os_user_shell.rs` (relayed `PATH`, stderr, stdin shutdown, and the
cross-user supervisor dial), `packages/tddy-spawn/tests/brokered_user_runner.rs` (stderr on both
paths) and `packages/tddy-spawn/whole/wiring-tests/tests/os_user_shell_through_a_supervisor.rs` — a real
`tddy-supervisor` run in-process (`tddy_supervisor::run`, one root-owned service authorizing the
caller), whose relay runs a command as `games` that runs an agent from a `0700` home of its own
(Linux, as root; a no-op otherwise).

## Supervised PTY spawns (`supervisor_pty.rs`)

An unprivileged daemon cannot become another OS user to open a PTY itself, so
`SupervisorTerminals::open` asks `tddy-supervisor`'s `SpawnPty` RPC to fork the
child with the slave side as its controlling terminal and hand back the master.
The caller binds a private handover socket in an owner-only temp directory,
wraps the requested argv under `/bin/sh -c 'exec "$@"'` (so `tool_path` stays
`/bin/sh`, which root's `exec_roots` already names), and receives the master
`OwnedFd` over that socket via `SCM_RIGHTS` (`recv_fd_over_socket`). The result
is a `UserTerminal { pid, master_fd }`: the caller adopts the master into its
PTY runtime, waits with `wait_for_exit` (polling `SessionStatus`, since the
supervisor reaps the child), and stops it with `stop` (`StopSession`). Over an
unsupervised backend `open` is an error.
The handover socket and its directory are removed once the accepted connection
carries the fd.
