# Changeset: Brokered Probe Exit-Status Decoding, Stderr Forwarding, and Non-Canonical SSH Config Listing

**Status**: 1-WIP
**Date**: 2026-12-15
**PR**: [#1250](https://github.com/uppin/tddy-coder/pull/1250)
**Branch**: `feature/supervised-rpi5/probe-exit-status-and-ssh-config`
**Base**: `feature/supervised-rpi5/relayed-shell-io`
**Complexity**: Small-Medium (3 — targeted fixes across `tddy-host-service` and `tddy-cli-sessions`)
**Snapshot mode:** full
**Affected Packages**: `tddy-host-service`, `tddy-cli-sessions`
**Related Feature Documentation**:
- [PRD-2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md](../../ft/daemon/1-WIP/PRD-2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md)
- [host-worktree-services.md](../../ft/daemon/host-worktree-services.md)
- [terminal-sessions.md](../../ft/daemon/terminal-sessions.md)

## Initial Discovery

- [2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config-initial-discovery.md](./2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config-initial-discovery.md)

## Prerequisites

- Depends on `n1` (`feature/supervised-rpi5/relayed-shell-io`) for `UserRunOutput.stderr`.
- No open `packages/*/docs/code-issues/` item is claimed or breached.

## Responsibility

Fix all brokered-probe regressions left over from `#1208` and make `ListSshConfigHosts`, `ListDerivedHosts`, `GetHostTooling` (git + gh), `GithubCli`, and `tmux` probes behave accurately on supervised hosts:
1. Convert brokered exit codes to Unix `ExitStatus` with proper wait-status encoding (`(code & 0xff) << 8`) instead of `from_raw(code)`.
2. Propagate `runner.run_blocking(...)` `Err` in `host_tooling/subprocess.rs` instead of swallowing it into `-1`.
3. Forward `UserRunOutput.stderr` in `host_tooling/subprocess.rs`, `github_cli.rs`, `host_private_key.rs`, and `tmux.rs`.
4. Replace in-process `path.canonicalize()` in `ssh_config.rs` with lexical path normalization so `0700 ~/.ssh` never fails with `EACCES`.

## Boundaries

- **Owns**:
  - `packages/tddy-host-service/src/host_tooling/subprocess.rs` (exit-status encoding, stderr forwarding, error propagation)
  - `packages/tddy-host-service/src/github_cli.rs` (stderr forwarding on brokered runs)
  - `packages/tddy-host-service/src/host_private_key.rs` (include stderr in `SpawnedHostUserFiles::capture` non-zero error message)
  - `packages/tddy-host-service/src/ssh_config.rs` (lexical path normalization instead of in-process `path.canonicalize()`)
  - `packages/tddy-cli-sessions/src/tmux.rs` (exit-status encoding + stderr forwarding on brokered runs)
- **Does NOT own**:
  - `tddy-supervisor` or `tddy-spawn` (`n1`)
  - `ssh_agent.rs` / `WellKnownAgentSockets` (`n3`)
  - `tddy-git` / `service_util.rs` (`n4`)
  - `SpawnPty` / `tmux/pane_env.rs` (`n5`)

## Placement

- **Unit**: Stack `#supervised-rpi5` (`2/5`)
- **Base**: `feature/supervised-rpi5/relayed-shell-io` (`n1`)
- **Branch**: `feature/supervised-rpi5/probe-exit-status-and-ssh-config`
- **Reason**: Directly consumes `UserRunOutput.stderr` introduced in `n1`, and unblocks `n5` (`supervised-pty-spawn`), whose tmux-wrapped agent startup depends on accurate `tmux.rs` exit-status and stderr classification.

## Dependencies

- **Depends on**:
  - `n1` (`feature/supervised-rpi5/relayed-shell-io`) — `UserRunOutput.stderr` (compile + behaviour).
- **Depended on by**:
  - `n5` (`feature/supervised-rpi5/supervised-pty-spawn`) — `tmux.rs` exit-status + stderr classification for tmux-wrapped CLI agents (behaviour).

## Draft PR contract

- Owned helpers (`exit_status_from_code`, `normalize_ssh_config_path`) compile and pass clippy (`cargo check -p tddy-host-service -p tddy-cli-sessions --all-targets`, `cargo clippy -p tddy-host-service -p tddy-cli-sessions -- -D warnings`).
- New/changed production behaviour paths carry `// TODO(probe-exit-status-and-ssh-config): implement` markers until `/green`.
- Acceptance and unit tests fail strictly on the missing `probe-exit-status-and-ssh-config` fixes.

## Green wave

- **Wave**: 2 (unmet dependency is Wave 1 `n1`; 1 dependent `n5` — co-leads Wave 2 ahead of Wave 3).

## Summary

Fixes Unix wait-status encoding (`code << 8`) and error propagation for brokered probes, forwards `UserRunOutput.stderr` across `tddy-host-service` and `tddy-cli-sessions`, and eliminates in-process `path.canonicalize()` in `ssh_config.rs`.

## Background

In `#1208`, `subprocess.rs` and `tmux.rs` passed raw exit codes into `ExitStatus::from_raw(code)` (which decodes `1` as `SIGHUP` with `code() == None`) and hardcoded empty `stderr: Vec::new()`. Meanwhile, `ssh_config.rs` still called `path.canonicalize()` in the daemon process after reading `~/.ssh/config` as the target OS user. On any supervised host, these bugs break `ListSshConfigHosts`, `ListDerivedHosts`, `GetHostTooling`, `GithubCli`, and `tmux`.

## Scope

1. `packages/tddy-host-service/src/host_tooling/subprocess.rs`:
   - Add `pub(crate) fn exit_status_from_code(code: i32) -> std::process::ExitStatus` encoding non-negative exit codes as `(code & 0xff) << 8` (and negative signal codes cleanly).
   - Send `Result<(Written, i32), String>` over the brokered channel so `runner.run_blocking(...)` `Err` returns `Err` from `StartedProbe::collect`, and forward `output.stderr` into `Written.stderr`.
2. `packages/tddy-host-service/src/github_cli.rs`:
   - Pass `output.stderr` (decoded as UTF-8) into `refusal_for_exit` / failure reporting when running through `BackendUserRunner`.
3. `packages/tddy-host-service/src/host_private_key.rs`:
   - Include trimmed `output.stderr` in the error message returned by `SpawnedHostUserFiles::capture` when `output.status != 0`, so `ssh_config::config_read_is_absent` matches `"No such file or directory"`.
4. `packages/tddy-host-service/src/ssh_config.rs`:
   - Add `normalize_ssh_config_path(path: &Path) -> PathBuf` (lexical `.` / `..` normalization) and use it for the `visited` cycle-detection set instead of calling `path.canonicalize()` on disk.
5. `packages/tddy-cli-sessions/src/tmux.rs`:
   - Add `exit_status_from_code(output.status)` (encoding `(code & 0xff) << 8`) and forward `stderr: output.stderr` in `run_tmux_as_user`.

## Technical Changes

### State A (After `n1`)
- `subprocess.rs:226` calls `ExitStatus::from_raw(code)`, sets `stderr: Vec::new()`, and swallows `runner.run_blocking` `Err` into `-1`.
- `tmux.rs:366` calls `ExitStatus::from_raw(output.status)` and sets `stderr: Vec::new()`.
- `host_private_key.rs:102` returns `Err(format!("{} exited with {}", program.display(), output.status))` without stderr.
- `github_cli.rs` drops `output.stderr` on brokered runs.
- `ssh_config.rs:95` calls `path.canonicalize()` in-process.

### State B (Target after `/green`)
- Both `subprocess.rs` and `tmux.rs` decode brokered exit codes via `(code & 0xff) << 8` (`status.code() == Some(code)`), forward `output.stderr`, and `subprocess.rs` propagates `runner.run_blocking` `Err`.
- `host_private_key.rs` appends stderr to non-zero exit errors; `github_cli.rs` inspects `output.stderr` on non-zero exits.
- `ssh_config.rs` normalizes paths lexically without touching the filesystem as the daemon user.

### Delta
- `packages/tddy-host-service/src/host_tooling/subprocess.rs`
- `packages/tddy-host-service/src/github_cli.rs`
- `packages/tddy-host-service/src/host_private_key.rs`
- `packages/tddy-host-service/src/ssh_config.rs`
- `packages/tddy-cli-sessions/src/tmux.rs`

## Implementation Milestones

Numbered green steps for `/green`:
1. Implement `exit_status_from_code` (`(code & 0xff) << 8` for `code >= 0`), `stderr` forwarding, and `Err` propagation in `packages/tddy-host-service/src/host_tooling/subprocess.rs`.
2. Forward `output.stderr` in `packages/tddy-host-service/src/github_cli.rs` and append `output.stderr` to non-zero exit errors in `packages/tddy-host-service/src/host_private_key.rs`.
3. Replace `path.canonicalize()` with lexical `normalize_ssh_config_path` in `packages/tddy-host-service/src/ssh_config.rs` while keeping `Include` cycle detection intact.
4. Implement `exit_status_from_code` and `stderr: output.stderr` forwarding in `packages/tddy-cli-sessions/src/tmux.rs`.
5. Run scoped verification: `./test -p tddy-host-service -p tddy-cli-sessions` and `cargo clippy -p tddy-host-service -p tddy-cli-sessions -- -D warnings`.

## Testing Plan

- **Acceptance tests**:
  1. `packages/tddy-host-service/tests/supervised_probes.rs`:
     - `list_ssh_config_hosts` parses `Host` aliases and `Include` directives when `HostUserFiles` serves paths that do not exist on the daemon's local filesystem (proving no in-process `canonicalize()`), and detects `Include` cycles without infinite recursion.
     - `list_ssh_config_hosts` returns empty `aliases` (not `Err`) when `SpawnedHostUserFiles` reports a brokered `cat` exit-1 `"No such file or directory"` error.
     - `SubprocessHostToolingProbe` brokered exit-1 (unset `git config`) and `gh auth status` stderr output are classified accurately, and a runner `Err` is surfaced as a probe failure naming the error rather than `"killed by a signal"`.
  2. `packages/tddy-cli-sessions/tests/tmux_brokered_output.rs`:
     - Brokered `tmux` exit-1 with `"no server running"` on stderr yields `status.code() == Some(1)` and classifies as an empty session list rather than an error.
- **Unit tests**:
  - `exit_status_from_code(0)` / `exit_status_from_code(1)` / `exit_status_from_code(127)` in `subprocess.rs` and `tmux.rs`.
  - `normalize_ssh_config_path` with `.`, `..`, and duplicate separators in `ssh_config.rs`.
  - `SpawnedHostUserFiles` formatting non-zero exit + stderr in `host_private_key.rs`.

## Acceptance Tests

Auto-approved by operator (2026-12-15) and verified failing on missing `probe-exit-status-and-ssh-config` implementation:
1. `packages/tddy-host-service/tests/supervised_probes.rs:41` — `list_ssh_config_hosts_parses_config_and_includes_without_in_process_canonicalize` (fails: `Unreadable("No such file or directory (os error 2)")` from in-process `canonicalize()`)
2. `packages/tddy-host-service/tests/supervised_probes.rs:68` — `list_ssh_config_hosts_returns_empty_when_brokered_cat_reports_missing_file_on_stderr` (fails: `Unreadable("/usr/bin/cat exited with 1")` because stderr is dropped)
3. `packages/tddy-host-service/tests/supervised_probes.rs:97` — `brokered_probe_output_decodes_nonzero_exit_code_forwards_stderr_and_surfaces_runner_errors` (fails: `status.code()` is `None` instead of `Some(1)`)
4. `packages/tddy-host-service/tests/supervised_probes.rs:122` — `exit_status_from_code_encodes_unix_wait_status_exit_byte` (fails: `status.code()` is `None` instead of `Some(1)`)
5. `packages/tddy-cli-sessions/tests/tmux_brokered_output.rs:8` — `brokered_tmux_output_decodes_exit_code_one_and_forwards_no_server_stderr` (fails: `status.code()` is `None` instead of `Some(1)`)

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
