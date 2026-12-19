# 2026-12-19 — Brokered probe exit-status decoding, stderr forwarding, and lexical SSH config paths
**Type:** Fix

Second node (`2/5`, Wave 2) of the `#supervised-rpi5` stack: fixes brokered-probe
regressions left over from `1/5` (relayed shell I/O, which introduced
`UserRunOutput.stderr`).

`host_tooling/subprocess.rs` gains `exit_status_from_code` (non-negative codes
encoded as `(code & 0xff) << 8`, negative signal codes passed through), forwards
`output.stderr` into `ProbeOutput.stderr`, and propagates
`runner.run_blocking(...)` `Err` from `StartedProbe::collect` instead of
swallowing it into `-1`. `github_cli.rs` needed no change — its `ask` already
classifies `output.stderr` at the base. `host_private_key.rs` appends trimmed
brokered stderr to `SpawnedHostUserFiles::capture` non-zero-exit errors, which is
what lets `ssh_config::config_read_is_absent` match `"No such file or
directory"` and return `Ok([])` on a fresh host. `ssh_config.rs` gains
`normalize_ssh_config_path` (lexical `.` / `..` normalization) and uses it for
the `Include` cycle-detection set instead of in-process `path.canonicalize()`,
so `ListSshConfigHosts` and `ListDerivedHosts` succeed on `0700 ~/.ssh` homes
the daemon user cannot stat. `tddy-cli-sessions/src/tmux.rs` gains its own
`exit_status_from_code` plus `stderr: output.stderr` in `run_tmux_as_user`, and
`host_tooling.rs` re-exports the shared helpers (2 lines).

Touched: `packages/tddy-host-service/src/host_tooling/subprocess.rs`,
`packages/tddy-host-service/src/host_tooling.rs` (re-export),
`packages/tddy-host-service/src/host_private_key.rs`,
`packages/tddy-host-service/src/ssh_config.rs`,
`packages/tddy-cli-sessions/src/tmux.rs`. Tests: `supervised_probes` 4/4,
`tmux_brokered_output` 1/1, plus unit tests for both `exit_status_from_code`
helpers, `normalize_ssh_config_path`, and the stderr-carrying capture format.
`host_tooling.rs` grew 542 → 544 production lines; its split is deferred pending
operator consent ([todo](../todo/2026-12-19-host-tooling-split.md)) because
dependent stack nodes share the file. Supervisor untouched.

Related PR: [#1250](https://github.com/uppin/tddy-coder/pull/1250).
Stack: `feature/supervised-rpi5/probe-exit-status-and-ssh-config` on
`feature/supervised-rpi5/relayed-shell-io`.
