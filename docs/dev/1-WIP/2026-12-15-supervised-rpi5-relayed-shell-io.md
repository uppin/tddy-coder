# Changeset: Supervisor Relayed Shell I/O, Stderr Socket, and Per-User PATH

**Status**: 1-WIP
**Date**: 2026-12-15
**PR**: [#1241](https://github.com/uppin/tddy-coder/pull/1241)
**Branch**: `feature/supervised-rpi5/relayed-shell-io`
**Base**: `master`
**Complexity**: Medium (5 — proto + supervisor relay/server + `tddy-spawn` `OsUserShell` / `BackendUserRunner` across 2 crates)
**Snapshot mode:** full
**Affected Packages**: `tddy-supervisor`, `tddy-spawn`
**Related Feature Documentation**:
- [PRD-2026-12-15-supervised-rpi5-relayed-shell-io.md](../../ft/supervisor/1-WIP/PRD-2026-12-15-supervised-rpi5-relayed-shell-io.md)
- [tddy-supervisor.md](../../ft/supervisor/tddy-supervisor.md)
- [clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md)

## Initial Discovery

- [2026-12-15-supervised-rpi5-relayed-shell-io-initial-discovery.md](./2026-12-15-supervised-rpi5-relayed-shell-io-initial-discovery.md)

## Prerequisites

- [2026-10-17-clone-passphrase-prompt-verification-gaps.md](../todo/2026-10-17-clone-passphrase-prompt-verification-gaps.md) — ⚠ DURING: this node resolves the supervised `SpawnRelayed` missing-stderr gap that blocked `ssh-add` failure reporting and wrong-passphrase retry on supervised hosts; the live multi-host LiveKit verification gaps in that record remain open.
- [2026-12-09-os-user-shell-wiring-seams.md](../todo/2026-12-09-os-user-shell-wiring-seams.md) — ⚠ DURING: `OsUserShell` keeps its private per-process relay socket directory for now; this node adds the matching private `stderr_socket` beside it without expanding scope into daemon wiring refactor.
- No open `packages/*/docs/code-issues/` item is claimed or breached (`packages/tddy-supervisor/docs/code-issues/oversized-file-server.md` is closed at 392 lines).

## Responsibility

Make `tddy-supervisor`'s `SpawnRelayed`, `tddy-spawn`'s `OsUserShell`, and `tddy-spawn`'s `BackendUserRunner` carry complete stdio and environment semantics for non-interactive and streamed as-user commands:
1. Optional caller-owned `stderr_socket` on `SpawnRelayedRequest` (same `lstat` + `SO_PEERCRED` gate as `relay_socket`).
2. Half-close-safe `relay::pump` (`SHUT_WR` closes child stdin without killing the child; full peer hangup still stops the child).
3. Per-user `PATH` in `OsUserShell::relayed_env`, real `stderr` in `OsUserShell::exec_relayed` & `streamed_relayed`, `UserRunOutput.stderr` in `BackendUserRunner`, and fixing `OsUserShell::runs_locally` so an unprivileged supervised daemon (`tddy`) actually relays cross-user commands (`mantas`) to `tddy-supervisor` instead of failing with `CannotBecomeUser` before dialling the socket.

## Boundaries

- **Owns**:
  - `packages/tddy-supervisor/proto/supervisor.proto` (`SpawnRelayedRequest.stderr_socket`, field 8)
  - `packages/tddy-supervisor/src/{request.rs,protocol.rs,server.rs,relay.rs}` (optional `stderr_socket` validation/pumping and half-close-safe stdin relay)
  - `packages/tddy-spawn/src/{os_user_shell.rs,brokered_user_runner.rs}` (`OsUserShell` relayed `PATH`, `stderr_socket`, stdin half-close; `UserRunOutput.stderr`)
- **Does NOT own**:
  - Fixing `ExitStatus::from_raw` or consuming `UserRunOutput.stderr` inside `tddy-host-service` / `tddy-cli-sessions` (owned by `n2`: `probe-exit-status-and-ssh-config`; note: downstream struct literals in `tddy-spawn` tests are updated here, while `tddy-host-service` and `tddy-cli-sessions` only read `output.status`/`output.stdout` so adding `pub stderr: Vec<u8>` is non-breaking to them)
  - Brokering `WellKnownAgentSockets` (`n3`), as-user git worktree ops (`n4`), or `SpawnPty` (`n5`)

## Placement

- **Unit**: Stack `#supervised-rpi5` (`1/5` — stack root)
- **Base**: `master`
- **Branch**: `feature/supervised-rpi5/relayed-shell-io`
- **Reason**: Root of the `#supervised-rpi5` linear stack. All 4 other nodes (`n2`..`n5`) depend on `UserRunOutput.stderr`, `OsUserShell` `PATH`, and/or stdin half-close delivered here.

## Dependencies

- **Depends on**: none (`master`).
- **Depended on by**:
  - `n2` (`probe-exit-status-and-ssh-config`) — consumes `UserRunOutput.stderr` (compile + behaviour).
  - `n3` (`brokered-agent-probe`) — consumes `OsUserShell` / `BackendUserRunner` `PATH` and `UserRunOutput.stderr` (behaviour).
  - `n4` (`as-user-worktree-ops`) — consumes `OsUserShell` `PATH` and `stderr` (behaviour).
  - `n5` (`supervised-pty-spawn`) — consumes `OsUserShell` stdin half-close, `PATH`, `stderr`, and shares `tddy-supervisor` proto/server files (behaviour + shared surface).

## Draft PR contract

- Every owned symbol in `tddy-supervisor` and `tddy-spawn` compiles cleanly (`cargo check -p tddy-supervisor -p tddy-spawn --all-targets`, `cargo clippy -p tddy-supervisor -p tddy-spawn -- -D warnings`).
- New/changed production behaviour paths carry `// TODO(relayed-shell-io): implement` markers where deferred to `/green`, while existing tests stay green or new tests fail strictly on the missing `relayed-shell-io` behaviour.
- Acceptance tests and unit/integration tests fail strictly because `relayed-shell-io` is not yet implemented.

## Green wave

- **Wave**: 1 (0 unmet behaviour dependencies; 4 transitive dependents — leads Wave 1).

## Summary

Adds optional `stderr_socket` relaying and half-close-safe stdin handling to `tddy-supervisor`'s `SpawnRelayed`, wires `OsUserShell` to pass a per-user `PATH` and relay stderr with stdin half-close, and exposes `UserRunOutput.stderr` on `BackendUserRunner`.

## Background

On a fresh supervised host (`DAEMON_USER=tddy` != `os_user=mantas`), `OsUserShell` and `BackendUserRunner` rely on `tddy-supervisor`'s `SpawnRelayed`. Today `relay::pump` calls `on_caller_gone()` as soon as `from_caller` hits EOF (killing `ssh-add` right after `tddy-ssh-key` writes the passphrase and shuts down stdin), discards child stderr (breaking `gh auth status`, `ssh-add` retry, `cat` missing-file classification, and `tmux`), and runs commands without `PATH` (breaking `tddy-tools list-models` and shell helpers).

## Scope

1. `tddy-supervisor`:
   - Add `optional string stderr_socket = 8;` to `SpawnRelayedRequest` in `proto/supervisor.proto`, `request::SpawnRelayedRequest`, and `protocol::spawn_relayed_{to,from}_wire`.
   - In `server::PrivilegedSurface::spawn_relayed`: when `request.stderr_socket` is `Some(path)`, validate and connect via `relay::connect_to_callers_socket(path, caller_uid)` before forking; pass `Option<UnixStream>` into `relay::relay`.
   - In `relay::relay` / `relay::pump`:
     - Add `pump_with_stderr(pid, stream, stderr_stream: Option<UnixStream>, stdio, on_caller_gone)` (keeping `pump` delegating with `None` for backwards compatibility).
     - When `stderr_stream` is `Some`, copy `stdio.stderr` to `stderr_stream` and shut down `stderr_stream` on EOF; when `None`, log stderr via `log_stderr`.
     - Distinguish caller stdin half-close (`SHUT_WR`: `from_caller` EOF while peer still reads stdout) from full caller disconnect (`drop(stream)` / `POLLHUP` / write-half closed): close child `stdin` on `from_caller` EOF without calling `on_caller_gone()`, and trigger `on_caller_gone()` only on full peer disconnect while the child is still running.
2. `tddy-spawn`:
   - Add `pub stderr: Vec<u8>` to `UserRunOutput` in `brokered_user_runner.rs` and populate it from `output.stderr`.
   - Add `relayed_path_for_home(home: &Path) -> String` (or use `pty_user_env_overrides`) in `os_user_shell.rs` so `OsUserShell::relayed_env` includes `PATH` (`<home>/.local/bin`, optional `spawn_path_extra`, and `/usr/local/bin:/usr/bin:/bin`).
   - Update `OsUserShell::relayed_spawn`, `exec_relayed`, and `streamed_relayed` to bind a private `stderr_socket`, pass `stderr_socket: Some(...)`, half-close stdin (`writer.shutdown().await`) in `exec_relayed` after writing `request.stdin`, and return real `stderr`.

## Technical Changes

### State A (Current on `master` `86baeb24d`)
- `SpawnRelayedRequest` has 7 fields (`os_user`, `tool_path`, `args`, `env`, `working_dir`, `relay_socket`, `scope`); no `stderr_socket`.
- `relay::pump` spawns `tokio::io::copy(&mut from_caller, &mut stdin)` followed unconditionally by `drop(stdin); on_caller_gone();`, and spawns `log_stderr(pid, stderr)`.
- `OsUserShell::relayed_env` inserts only `HOME` and optional `SSH_AUTH_SOCK`; `exec_relayed` leaves `writer` open and returns `stderr: Vec::new()`; `streamed_relayed` returns `stderr: Box::new(tokio::io::empty())`.
- `UserRunOutput` has `{ status: i32, stdout: Vec<u8> }`.

### State B (Target after `/green`)
- `SpawnRelayedRequest` has `optional string stderr_socket = 8` (`pub stderr_socket: Option<PathBuf>` in Rust); `server::spawn_relayed` validates it with `connect_to_callers_socket` before fork.
- `relay::pump_with_stderr` copies stderr to `stderr_stream` when `Some` (or logs when `None`), closes child stdin on caller `SHUT_WR` without invoking `on_caller_gone()`, and still invokes `on_caller_gone()` on full caller hangup.
- `OsUserShell::relayed_env` sets `PATH` for `os_user`; `exec_relayed` and `streamed_relayed` bind `stderr_socket`, half-close stdin on `exec_relayed`, and deliver real `stderr`.
- `UserRunOutput` has `{ status: i32, stdout: Vec<u8>, stderr: Vec<u8> }`.

### Delta
- `packages/tddy-supervisor/proto/supervisor.proto`
- `packages/tddy-supervisor/src/request.rs`
- `packages/tddy-supervisor/src/protocol.rs`
- `packages/tddy-supervisor/src/relay.rs`
- `packages/tddy-supervisor/src/server.rs`
- `packages/tddy-spawn/src/os_user_shell.rs`
- `packages/tddy-spawn/src/brokered_user_runner.rs`

## Implementation Milestones

Numbered green steps for `/green`:
1. In `packages/tddy-supervisor/src/relay.rs`, implement `pump_with_stderr`: copy `stdio.stderr` to `stderr_stream` when `Some` (shutting it down on EOF) and keep `log_stderr` when `None`; on `from_caller` EOF, drop child `stdin` without calling `on_caller_gone()`, and watch for full peer hangup (`to_caller` write-closed / `POLLHUP` before stdout EOF) to invoke `on_caller_gone()` so dropped callers still terminate live children.
2. In `packages/tddy-supervisor/src/server.rs`, connect to `request.stderr_socket` via `connect_to_callers_socket` before spawning and pass the stream to `relay::relay_with_stderr`.
3. In `packages/tddy-spawn/src/os_user_shell.rs`, implement `relayed_path_for_home` inside `relayed_env` (prepending `<home>/.local/bin` and `spawn_path_extra_for_home` ahead of `/usr/local/bin:/usr/bin:/bin`), bind a second private socket for `stderr_socket` in `relayed_spawn`, call `writer.shutdown().await` in `exec_relayed` after writing `request.stdin`, concurrently drain `stdout` and `stderr`, and wire `stderr` into `StreamedExec` in `streamed_relayed`.
4. In `packages/tddy-spawn/src/brokered_user_runner.rs`, populate `UserRunOutput.stderr` from `output.stderr`.
5. Run scoped verification: `./test -p tddy-supervisor -p tddy-spawn` and `cargo clippy -p tddy-supervisor -p tddy-spawn -- -D warnings`.

## Testing Plan

- **Acceptance tests**:
  1. `packages/tddy-supervisor/tests/relayed_io.rs`:
     - Real `tddy-supervisor` process: caller half-closes stdin (`SHUT_WR`) on a child that reads stdin to EOF and writes to both stdout and stderr → child exits 0, all stdout arrives on `relay_socket`, all stderr arrives on `stderr_socket`.
     - Real `tddy-supervisor` process: `SpawnRelayedRequest` with a symlink/relative `stderr_socket` is denied (`SupervisorError::Denied`) and spawns no child.
  2. `packages/tddy-spawn/tests/os_user_shell.rs`:
     - `OsUserShell::exec` and `OsUserShell::streamed` against a real `tddy-supervisor` deliver child `stderr`, survive caller `stdin.shutdown()`, and find standard binaries on `PATH`.
- **Unit/integration tests**:
  - `packages/tddy-supervisor/src/relay.rs`: `pump_with_stderr` relays stderr to `stderr_stream`; half-closing `caller_write` delivers stdin EOF to `cat` and completes stdout without firing `on_caller_gone`; dropping `caller` completely still fires `on_caller_gone`.
  - `packages/tddy-supervisor/src/protocol.rs`: `SpawnRelayedRequest` round-trips `stderr_socket: Some(...)` and `None`.
  - `packages/tddy-spawn/src/os_user_shell.rs`: `relayed_env` includes `PATH` with `<home>/.local/bin` and `/usr/bin`.
  - `packages/tddy-spawn/tests/brokered_user_runner.rs`: `BackendUserRunner` populates `UserRunOutput.stderr`.

## Acceptance Tests

Approved by operator (2026-12-15) and verified failing on missing `relayed-shell-io` implementation:
1. `packages/tddy-supervisor/tests/relayed_io.rs:41` — `a_relayed_child_completes_after_caller_stdin_half_close_and_streams_stdout_and_stderr_separately` (fails: `supervisor connects to stderr_socket: Elapsed(())`)
2. `packages/tddy-supervisor/tests/relayed_io.rs:101` — `a_relayed_spawn_with_a_symlink_stderr_socket_is_denied_without_spawning` (fails: `expected the request to be denied`)
3. `packages/tddy-spawn/tests/os_user_shell.rs:105` — `an_other_user_shell_under_a_supervisor_backend_dials_the_supervisor_socket_rather_than_failing_with_cannot_become_user` (fails: aborts with `CannotBecomeUser` instead of dialling socket)
4. `packages/tddy-spawn/tests/os_user_shell.rs:135` — `a_relayed_os_user_shell_sets_path_for_the_target_user` (fails: `relayed environment must include PATH`)
5. `packages/tddy-spawn/tests/brokered_user_runner.rs:62` — `a_brokered_run_returns_the_programs_stderr_alongside_stdout` (fails: `left: "", right: "from-stderr"`)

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
