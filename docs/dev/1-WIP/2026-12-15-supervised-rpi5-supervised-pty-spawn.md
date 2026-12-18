# Changeset: Supervisor-Brokered PTY Spawn, As-User Tmux Pane Env, and Per-User Agent Binary Resolution

**Status**: 1-WIP
**Date**: 2026-12-15
**PR**: [#1253](https://github.com/uppin/tddy-coder/pull/1253)
**Branch**: `feature/supervised-rpi5/supervised-pty-spawn`
**Base**: `feature/supervised-rpi5/as-user-worktree-ops`
**Complexity**: High (9 — supervisor `SpawnPty` RPC + `SCM_RIGHTS` + `ForkBroker` PTY mode, `tddy-pty` adopted master, `tddy-spawn` broker client, `tddy-cli-sessions` supervised PTY + as-user tmux `pane_env`, `tddy-agent-launch` per-user binary resolution, `tddy-daemon` wiring)
**Snapshot mode:** full
**Affected Packages**: `tddy-supervisor`, `tddy-pty`, `tddy-spawn`, `tddy-cli-sessions`, `tddy-agent-launch`, `tddy-daemon`
**Related Feature Documentation**:
- [PRD-2026-12-15-supervised-rpi5-supervised-pty-spawn.md](../../ft/supervisor/1-WIP/PRD-2026-12-15-supervised-rpi5-supervised-pty-spawn.md)
- [tddy-supervisor.md](../../ft/supervisor/tddy-supervisor.md)
- [claude-cli-session.md](../../ft/daemon/claude-cli-session.md)
- [terminal-sessions.md](../../ft/daemon/terminal-sessions.md)

## Initial Discovery

- [2026-12-15-supervised-rpi5-supervised-pty-spawn-initial-discovery.md](./2026-12-15-supervised-rpi5-supervised-pty-spawn-initial-discovery.md)

## Prerequisites

- [2026-08-02-tddy-supervisor-follow-ups.md](../todo/2026-08-02-tddy-supervisor-follow-ups.md) — ⚠ DURING: resolves PTY brokering (`SpawnPty` + `SCM_RIGHTS`); other follow-up items in that file remain open.
- [2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md](../todo/2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md) — ⚠ DURING: resolves supervisor PTY brokering; other deliberate gaps in that file remain open.
- [2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md](../todo/2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md) — ⚠ DURING: routes tmux client tabs through supervisor `SpawnPty` alongside brokered tmux listing.
- [2026-11-08-install-renders-configured-harness-exec-roots.md](../todo/2026-11-08-install-renders-configured-harness-exec-roots.md) — ⚠ DURING: supervised PTY launches invoke `/bin/sh -c 'exec "$@"' sh <argv...>` under existing `/bin/sh` `exec_roots`, so user-installed CLIs work without granting root trust to user-writable `~/.local/bin`.
- [2026-12-09-os-user-shell-wiring-seams.md](../todo/2026-12-09-os-user-shell-wiring-seams.md) — ⚠ DURING: `SupervisorPtyBroker` binds its private handover socket in the same per-process temp socket directory.
- Depends on `n1` (`feature/supervised-rpi5/relayed-shell-io`) for `OsUserShell` stdin half-close, `PATH`, `stderr`, and shared `tddy-supervisor` proto/server files.
- Depends on `n2` (`feature/supervised-rpi5/probe-exit-status-and-ssh-config`) for accurate `tmux.rs` exit-status and stderr classification.
- No open `packages/*/docs/code-issues/` item is claimed or breached; new supervisor PTY logic lives in `packages/tddy-supervisor/src/pty_broker.rs` to keep `server.rs` well under the 500-line budget.

## Responsibility

Unblock interactive CLI coding-agent sessions (`claude-cli`, `cursor-cli`, `codex-cli`, `opencode-cli`) and user terminal/tmux tabs on a default supervised install (`DAEMON_USER=tddy` != `os_user=mantas`):
1. `tddy-supervisor`: `SpawnPty` RPC + `SCM_RIGHTS` PTY master fd handover + `ForkBroker` PTY spawn mode.
2. `tddy-pty`: `AdoptedPtyMaster` + `PtyRuntime::adopt_with_exit_hook` (transport-agnostic adoption of an `OwnedFd` master).
3. `tddy-spawn`: `SupervisorPtyBroker` (`SCM_RIGHTS` receiver + `/bin/sh -c 'exec "$@"'` wrapper + exit/stop wiring).
4. `tddy-cli-sessions`: `CliSessionManager` supervised cross-user PTY routing + as-user tmux `pane_env` file writing without `libc::chown`.
5. `tddy-agent-launch` & `tddy-daemon`: `HostCodingAgents::resolve_for_user` resolving `os_user`'s binary via `OsUserShell`, plus daemon wiring of `SpawnBackendChoice` into `CliSessionManager` and `HostCodingAgents`.

## Boundaries

- **Owns**:
  - `packages/tddy-supervisor/proto/supervisor.proto` (`SpawnPty` RPC, `SpawnPtyRequest`)
  - `packages/tddy-supervisor/src/{pty_broker.rs,request.rs,protocol.rs,policy.rs,server.rs,server/rpc.rs,client.rs,supervisor.rs,spawn_broker/fork_broker.rs,lib.rs}`
  - `packages/tddy-pty/src/{adopted.rs,runtime.rs,lib.rs}`
  - `packages/tddy-spawn/src/{supervisor_pty.rs,lib.rs}`
  - `packages/tddy-cli-sessions/src/{cli_session_manager.rs,cli_session_manager/pty_spawn.rs,tmux/pane_env.rs,tmux/session.rs}`
  - `packages/tddy-agent-launch/src/{spec_launch.rs,host_coding_agents.rs,cli_agent_steps.rs,opencode_cli_spawn/harness_launch.rs}`
  - `packages/tddy-daemon/src/runtime/` (wiring `SpawnBackendChoice` into `CliSessionManager` / `HostCodingAgents`)
- **Does NOT own**:
  - `SpawnRelayed` / `OsUserShell` core (`n1`)
  - `tddy-host-service` probes or `WellKnownAgentSockets` (`n2`, `n3`)
  - `tddy-git` / `service_util` worktree ops (`n4`)

## Placement

- **Unit**: Stack `#supervised-rpi5` (`5/5` — stack tip)
- **Base**: `feature/supervised-rpi5/as-user-worktree-ops` (`n4`)
- **Branch**: `feature/supervised-rpi5/supervised-pty-spawn`
- **Reason**: Depends on `n1` (`OsUserShell` stdin half-close + `PATH` + `stderr`, plus shared `supervisor.proto`/`server.rs`/`client.rs`) and `n2` (`tmux.rs` exit-status + stderr fix); sits as Wave 3 stack tip above Wave 3 sibling `n4` (`as-user-worktree-ops`) so the full stack delivers end-to-end session start on a fresh supervised host.

## Dependencies

- **Depends on**:
  - `n1` (`feature/supervised-rpi5/relayed-shell-io`) — `OsUserShell` stdin half-close, `PATH`, `stderr`; shared `supervisor.proto`/`server.rs`/`client.rs` (behaviour + shared files).
  - `n2` (`feature/supervised-rpi5/probe-exit-status-and-ssh-config`) — `tmux.rs` exit-status + stderr classification for tmux-wrapped CLI agents (behaviour).
  - `n4` (`feature/supervised-rpi5/as-user-worktree-ops`) — linear stack base only (Wave 3 sibling; minimal wiring overlap in `tddy-daemon/src/runtime/mount_host.rs`).
- **Depended on by**: none (stack tip).

## Draft PR contract

- All owned types, RPC definitions, and entrypoints compile and pass clippy (`cargo check -p tddy-supervisor -p tddy-pty -p tddy-spawn -p tddy-cli-sessions -p tddy-agent-launch -p tddy-daemon --all-targets`, `cargo clippy -p tddy-supervisor -p tddy-pty -p tddy-spawn -p tddy-cli-sessions -p tddy-agent-launch -p tddy-daemon -- -D warnings`).
- Deferred production bodies carry `// TODO(supervised-pty-spawn): implement` markers until `/green`.
- Acceptance and unit tests fail strictly on the missing `supervised-pty-spawn` implementation.

## Green wave

- **Wave**: 3 (unmet behaviour dependencies in Wave 1 `n1` and Wave 2 `n2`; 0 dependents).

## Summary

Adds `SpawnPty` + `SCM_RIGHTS` PTY master handover to `tddy-supervisor`, transport-agnostic `AdoptedPtyMaster` adoption to `tddy-pty`, `SupervisorPtyBroker` to `tddy-spawn`, supervised cross-user PTY routing and as-user tmux `pane_env` writing to `tddy-cli-sessions`, and per-user agent binary resolution to `tddy-agent-launch`.

## Background

Even once host listing (`n1`–`n3`) and worktree creation (`n4`) work as `os_user`, starting a `claude-cli`, `cursor-cli`, `codex-cli`, `opencode-cli`, or terminal/tmux session on a default supervised host fails because:
1. `tddy-terminal-rpc::pty_runtime` refuses with `CannotBecomeUser` whenever `daemon_user != os_user`.
2. `tddy-cli-sessions::tmux::pane_env` calls `libc::chown` as unprivileged `tddy` (`EPERM`).
3. `tddy-agent-launch::HostCodingAgents` looks up binaries under `tddy`'s `$HOME/.local/bin` instead of `os_user`'s.

## Scope

1. `tddy-supervisor`:
   - `proto/supervisor.proto`: add `SpawnPtyRequest` + `rpc SpawnPty (SpawnPtyRequest) returns (SpawnedProcess);`.
   - `request.rs`, `protocol.rs`, `client.rs`, `server/rpc.rs`, `server.rs`, `policy.rs`: wire `SpawnPtyRequest` through `resolve_spawn(SpawnKind::Pty, ...)` (`EnvironmentBase::Exactly`, `exec_roots`, `mapped_users`, `working_dir`, optional `scope`).
   - `pty_broker.rs` (new submodule): `open_pty_pair(rows, cols, target_uid, target_gid)`, `send_fd_over_socket(stream, fd)` / `recv_fd_over_socket(stream)` using `SCM_RIGHTS` (`sendmsg`/`recvmsg`).
   - `spawn_broker/fork_broker.rs` & `supervisor.rs`: add `StdioMode::Pty { slave_fd }` (child calls `ioctl(slave_fd, TIOCSCTTY, 0)` after `setsid` and `dup2`s to 0/1/2; parent closes slave and returns master `OwnedFd`), tracked in `Supervisor.sessions`.
2. `tddy-pty`:
   - `adopted.rs` (new submodule): `AdoptedPtyMaster` wrapping `OwnedFd` implementing `portable_pty::MasterPty` (`TIOCSWINSZ`/`TIOCGWINSZ`, `try_clone_reader`, `take_writer`, `as_raw_fd`), plus `AdoptedPtySpec`.
   - `runtime.rs`: `PtyRuntime::adopt_with_exit_hook(registry, pty_registry, adopted, ready_tx, exit_hook)`.
3. `tddy-spawn`:
   - `supervisor_pty.rs` (new submodule): `SupervisorPtyBroker` binding a private caller-owned Unix socket, wrapping `argv` with `/bin/sh -c 'exec "$@"' sh <argv...>`, calling `SupervisorClient::spawn_pty`, receiving the PTY master `OwnedFd` via `SCM_RIGHTS`, and returning `SupervisedPtyHandle { pid, master_fd, exit_future, stop_hook }`.
4. `tddy-cli-sessions`:
   - `cli_session_manager.rs` & `pty_spawn.rs`: hold optional `SpawnBackendChoice` (wired at daemon startup); when supervised and `os_user != daemon_user`, spawn through `SupervisorPtyBroker` + `tddy_pty::PtyRuntime::adopt_with_exit_hook`.
   - `tmux/pane_env.rs` & `tmux/session.rs`: add `write_pane_env_file_via_shell(shell, session_id, env) -> Result<PathBuf, TmuxError>` writing a `0600` file owned by `os_user` over stdin without `libc::chown` and without secrets on argv; route cross-user supervised tmux launches through it.
5. `tddy-agent-launch` & `tddy-daemon`:
   - `spec_launch.rs` & `host_coding_agents.rs`: add `HostCodingAgents::resolve_for_user(id, binary_override, os_user, user_shell)` resolving daemon deps (`tddy-tools`) on the daemon host and the agent binary via `RemoteShell` (`command -v` with `os_user`'s `$HOME/.local/bin` + `spawn_path_extra` + `PATH`) when supervised and `os_user != daemon_user`.
   - Wire `SpawnBackendChoice` into `CliSessionManager` and CLI launch paths in `tddy-daemon/src/runtime/` and `tddy-agent-launch`.

## Technical Changes

### State A (After `n4`)
- `tddy-supervisor` has no `SpawnPty` RPC; `tddy-pty` only spawns local `portable_pty` pairs.
- `CliSessionManager::spawn_tool_on` unconditionally calls `tddy_terminal_rpc::PtyRuntime::spawn_with_exit_hook`, which refuses with `CannotBecomeUser` when `daemon_user != os_user`.
- `tmux/pane_env.rs` calls `libc::chown`, failing with `EPERM` when unprivileged.
- `HostCodingAgents::resolve` searches only `DaemonToolHost` (`tddy`'s `$HOME/.local/bin`).

### State B (Target after `/green`)
- `tddy-supervisor` serves `SpawnPty`, handing the PTY master `OwnedFd` over a validated caller-owned Unix socket via `SCM_RIGHTS`.
- `tddy-pty` adopts the master `OwnedFd` through `AdoptedPtyMaster` + `PtyRuntime::adopt_with_exit_hook`.
- `CliSessionManager` spawns cross-user supervised PTYs via `SupervisorPtyBroker` and writes tmux `pane_env` files as `os_user` over `OsUserShell` stdin.
- `HostCodingAgents::resolve_for_user` finds binaries installed under `os_user`'s `$HOME/.local/bin` / `spawn_path_extra`.

### Delta
- `packages/tddy-supervisor/proto/supervisor.proto`
- `packages/tddy-supervisor/src/{pty_broker.rs,request.rs,protocol.rs,policy.rs,server.rs,server/rpc.rs,client.rs,supervisor.rs,spawn_broker/fork_broker.rs,lib.rs}`
- `packages/tddy-pty/src/{adopted.rs,runtime.rs,lib.rs}`
- `packages/tddy-spawn/src/{supervisor_pty.rs,lib.rs}`
- `packages/tddy-cli-sessions/src/{cli_session_manager.rs,cli_session_manager/pty_spawn.rs,tmux/pane_env.rs,tmux/session.rs}`
- `packages/tddy-agent-launch/src/{spec_launch.rs,host_coding_agents.rs,cli_agent_steps.rs,opencode_cli_spawn/harness_launch.rs}`
- `packages/tddy-daemon/src/runtime/mount_host.rs`

## Implementation Milestones

Numbered green steps for `/green`:
1. Implement `open_pty_pair`, `send_fd_over_socket`, and `recv_fd_over_socket` in `packages/tddy-supervisor/src/pty_broker.rs`, add `StdioMode::Pty` to `spawn_broker/fork_broker.rs` and `supervisor.rs`, and wire `PrivilegedSurface::spawn_pty` in `server.rs` / `server/rpc.rs` / `client.rs`.
2. Implement `AdoptedPtyMaster` (`packages/tddy-pty/src/adopted.rs`) and `PtyRuntime::adopt_with_exit_hook` (`packages/tddy-pty/src/runtime.rs`).
3. Implement `SupervisorPtyBroker` in `packages/tddy-spawn/src/supervisor_pty.rs`.
4. Implement supervised cross-user PTY routing in `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` and `write_pane_env_file_via_shell` in `packages/tddy-cli-sessions/src/tmux/pane_env.rs` / `session.rs`.
5. Implement `HostCodingAgents::resolve_for_user` in `packages/tddy-agent-launch/src/spec_launch.rs` (and wire call sites in `cli_agent_steps.rs` / `harness_launch.rs` and `tddy-daemon/src/runtime/`).
6. Run scoped verification: `./test -p tddy-supervisor -p tddy-pty -p tddy-spawn -p tddy-cli-sessions -p tddy-agent-launch -p tddy-daemon` and `cargo clippy -p tddy-supervisor -p tddy-pty -p tddy-spawn -p tddy-cli-sessions -p tddy-agent-launch -p tddy-daemon -- -D warnings`.

## Testing Plan

- **Acceptance tests**:
  1. `packages/tddy-supervisor/tests/spawn_pty.rs`:
     - Real `tddy-supervisor` process: `SpawnPty` returns a live PID and sends a PTY master `OwnedFd` over `pty_socket` via `SCM_RIGHTS`; writing to the master reaches the child, child output returns over the master, `TIOCSWINSZ` resize updates `stty size`, and `SessionStatus` reports the child's exit code.
     - Real `tddy-supervisor` process: `SpawnPty` with a symlink/relative `pty_socket` is refused (`SupervisorError::Denied`) without spawning.
  2. `packages/tddy-pty/tests/adopted_pty.rs`:
     - `PtyRuntime::adopt_with_exit_hook` drives an adopted PTY master `OwnedFd` through `TaskChannel` and `PtyRegistry`, pumping stdin/stdout, applying resize, invoking `exit_hook`, and reporting terminal exit status.
  3. `packages/tddy-cli-sessions/tests/supervised_pane_env.rs`:
     - `write_pane_env_file_via_shell` writes a `0600` file via `RemoteShell` stdin without calling `libc::chown` and without placing any env value in shell arguments.
  4. `packages/tddy-agent-launch/tests/per_user_agent_resolve.rs`:
     - `HostCodingAgents::resolve_for_user` resolves a binary under `os_user`'s `$HOME/.local/bin` via `RemoteShell` when absent from the daemon's own `PATH`/`$HOME`, and fails with `ToolError::Unresolvable` when missing.
- **Unit tests**:
  - `tddy-supervisor/src/protocol.rs`: `SpawnPtyRequest` proto round-trip.
  - `tddy-supervisor/src/pty_broker.rs`: `send_fd_over_socket` / `recv_fd_over_socket` round-trip over a Unix socketpair.
  - `tddy-pty/src/adopted.rs`: `AdoptedPtyMaster::resize` + `get_size` round-trip on a real PTY pair.
  - `tddy-spawn/src/supervisor_pty.rs`: `/bin/sh -c 'exec "$@"' sh <argv...>` argv wrapping preserves arguments with spaces/quotes verbatim.

## Acceptance Tests

Auto-approved by operator (2026-12-15) and verified failing on missing `supervised-pty-spawn` implementation:
1. `packages/tddy-supervisor/tests/spawn_pty.rs:42` — `spawn_pty_hands_back_a_live_master_fd_with_controlling_tty_and_exit_status` (fails: `SpawnPty not implemented`)
2. `packages/tddy-supervisor/tests/spawn_pty.rs:84` — `spawn_pty_refuses_a_symlink_pty_socket_without_spawning` (fails: `Unavailable("SpawnPty not implemented")` instead of `Denied`)
3. `packages/tddy-pty/tests/adopted_pty.rs:36` — `adopted_pty_master_applies_and_reads_window_size` (fails: `AdoptedPtyMaster::resize not implemented`)
4. `packages/tddy-pty/tests/adopted_pty.rs:55` — `adopt_with_exit_hook_pumps_output_and_reports_terminal_status` (fails: `PtyRuntime::adopt_with_exit_hook not implemented`)
5. `packages/tddy-cli-sessions/tests/supervised_pane_env.rs:54` — `write_pane_env_file_via_shell_sends_secrets_only_on_stdin_and_returns_user_owned_path` (fails: `write_pane_env_file_via_shell not implemented`)
6. `packages/tddy-agent-launch/tests/per_user_agent_resolve.rs:48` — `resolve_for_user_finds_an_agent_binary_under_the_target_users_home_via_remote_shell` (fails: `HostCodingAgents::resolve_for_user not implemented`)
7. `packages/tddy-agent-launch/tests/per_user_agent_resolve.rs:82` — `resolve_for_user_returns_unresolvable_when_user_shell_cannot_find_the_binary` (fails: `HostCodingAgents::resolve_for_user not implemented`)

## TODO

- [x] Discovery complete and persisted
- [x] Scope & API boundaries defined
- [x] Deferred-work & code-issues cross-check completed
- [x] PRD drafted
- [x] Owned API surface published (Pass 2 step 6d)
- [x] Acceptance tests written, reviewed by operator, and confirmed failing (Pass 2 step 6e)
- [x] Unit/integration tests written and confirmed failing (Pass 2 step 6f)
- [ ] Implementation complete and scoped tests green (`/green`)
- [ ] Validation & PR wrap (`/pr-wrap`)
