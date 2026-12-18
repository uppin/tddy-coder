# PRD: Brokered Probe Exit-Status Decoding, Stderr Forwarding, and Non-Canonical SSH Config Listing

**Status**: Draft (`1-WIP`)
**Date**: 2026-12-15
**Product Area**: `daemon`
**Related Changeset**: [2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md](../../../dev/1-WIP/2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md)
**Streak**: `#supervised-rpi5` (`2/5`)

## Problem

Even after `#1208` routed as-user host probes (`GetHostTooling`, `GithubCli`, `SpawnedHostUserFiles`, `tmux`) through `BackendUserRunner`, three bugs break host listing, host tooling diagnostics, and tmux probing on every supervised host:

1. **Corrupted exit status & swallowed spawn errors**: `host_tooling/subprocess.rs:226` and `tddy-cli-sessions/src/tmux.rs:366` construct `std::process::ExitStatus::from_raw(code)` from a plain exit code instead of shifting it into the Unix wait-status exit-code byte (`code << 8`). On Linux/macOS, `from_raw(1)` decodes as signal 1 (`SIGHUP`) with `status.code() == None`, turning ordinary exit-1 results (`git config` unset, `gh auth status` logged out, `tmux has-session` absent) into `"was killed by a signal"`. In addition, `subprocess.rs:118-127` swallows `runner.run_blocking(...)` `Err` into `-1` instead of returning the error.
2. **Dropped stderr across brokered probes**: `subprocess.rs`, `tmux.rs`, `host_private_key.rs`, and `github_cli.rs` still hardcode empty `stderr: Vec::new()` (or omit stderr from failure messages) even when `BackendUserRunner` now returns `UserRunOutput.stderr` (`#supervised-rpi5 1/5`). As a result:
   - `gh auth status` (which writes its status to stderr) produces empty output and always fails `GetHostTooling`.
   - `GithubCli::ask` cannot classify `"not logged into"` from stderr.
   - `SpawnedHostUserFiles::capture` formats only `"/usr/bin/cat exited with 1"`, so `ssh_config::config_read_is_absent` fails to recognize a missing `~/.ssh/config` on a fresh host.
   - `tmux` cannot classify `"no server running"` / `"can't find session"` from stderr.
3. **In-process `path.canonicalize()` on `0700 ~/.ssh/config`**: `packages/tddy-host-service/src/ssh_config.rs:95-97` calls `path.canonicalize()` directly inside the daemon process (`tddy`) after `files.read_as_user(...)` already succeeded as `mantas`, failing with `Permission denied` on any user whose `~/.ssh` is `0700` (OpenSSH's required mode).

## Goals

- Decode brokered exit codes into valid Unix `ExitStatus` values (`code << 8` when `code >= 0`, signal wait-status when negative) via a shared helper, and propagate `runner.run_blocking` `Err` in `host_tooling/subprocess.rs`.
- Forward `UserRunOutput.stderr` through `host_tooling/subprocess.rs`, `github_cli.rs`, `host_private_key.rs`, and `tddy-cli-sessions/src/tmux.rs`.
- Remove in-process filesystem `path.canonicalize()` from `ssh_config.rs` (using lexical path normalization for `Include` cycle detection) so `ListSshConfigHosts` and `ListDerivedHosts` succeed on both absent and `0700`-protected `~/.ssh/config`.

## Non-Goals

- Changing `tddy-supervisor` or `tddy-spawn` (`#supervised-rpi5 1/5`).
- Brokering ssh-agent socket discovery (`#supervised-rpi5 3/5`), git worktree ops (`#supervised-rpi5 4/5`), or PTY spawning (`#supervised-rpi5 5/5`).

## Requirements

1. **Valid wait-status reconstruction**:
   - A brokered exit code `0` produces `status.success() == true` and `status.code() == Some(0)`.
   - A brokered non-zero exit code `c > 0` (e.g. `1`, `2`) produces `status.code() == Some(c)` and `status.signal() == None`.
   - A brokered transport error (`Err(msg)`) in `host_tooling/subprocess.rs` surfaces as `Err(msg)` from `StartedProbe::collect` rather than a fabricated `-1` exit status.
2. **Stderr forwarding**:
   - `host_tooling/subprocess.rs` delivers `UserRunOutput.stderr` into `ProbeOutput.stderr`.
   - `tddy-cli-sessions/src/tmux.rs` delivers `UserRunOutput.stderr` into `std::process::Output.stderr`.
   - `tddy-host-service/src/github_cli.rs` classifies `UserRunOutput.stderr` on non-zero exit (matching `NotLoggedIn` and reporting stderr on `Failed`).
   - `tddy-host-service/src/host_private_key.rs` (`SpawnedHostUserFiles::capture`) includes `UserRunOutput.stderr` in its error string when `output.status != 0`, so `ssh_config::config_read_is_absent` recognises `"No such file or directory"` and returns `Ok([])` on a fresh host with no `~/.ssh/config`.
3. **No in-process `canonicalize()` in `ssh_config.rs`**:
   - `aliases_from_config_file` tracks visited files using normalized paths (resolving `.` / `..` lexically without calling `std::path::Path::canonicalize()` on disk), preserving `Include` cycle protection while never touching the user's `0700 ~/.ssh` directory as the daemon's own user.

## Acceptance Criteria

- `list_ssh_config_hosts` succeeds when `HostUserFiles` reads a file inside a non-existent or daemon-unreadable path (no in-process `canonicalize()`), and returns `Ok(SshConfigHostList { aliases: [] })` when `read_as_user` returns a `cat: ...: No such file or directory` error from a brokered run.
- `SubprocessHostToolingProbe` with a supervised/brokered runner classifies exit-1 `git config` as unset (not `"killed by a signal"`), classifies `gh auth status` writing to stderr as authenticated or not-logged-in (not `Failed`), and surfaces runner `Err` as a probe error naming the cause.
- `tmux::run_tmux_as_user` with a brokered runner preserves exit code 1 (`status.code() == Some(1)`) and forwards stderr so `"no server running"` classifies as an empty session list rather than an error.
