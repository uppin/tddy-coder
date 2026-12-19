# 2026-12-19 — Brokered probe exit-status decoding, stderr forwarding, and lexical SSH config paths

**Type:** Fix

Brokered as-user probes now decode exit codes into valid Unix wait statuses
(`(code & 0xff) << 8` via `exit_status_from_code` in `tddy-host-service` and
`tddy-cli-sessions`), so an ordinary exit-1 (`git config` unset, `gh auth status`
logged out, absent tmux server) no longer reads as "killed by a signal". Brokered
stderr is forwarded end to end — `ProbeOutput.stderr`, `GithubCli` refusal
classification, `SpawnedHostUserFiles::capture` errors (which is how a missing
`~/.ssh/config` is recognised), and `run_tmux_as_user` — and a runner transport
failure surfaces as the probe's `Err` instead of a fabricated `-1` status.
`ssh_config.rs` tracks `Include` cycles with lexically normalized paths, never
calling `canonicalize()` in the daemon process, so `0700 ~/.ssh` homes list
without `EACCES`.

State B lives in [host-tooling-probe.md](../host-tooling-probe.md) (brokered
wait-status reconstruction) and [host-service.md](../host-service.md) § RPC table
(`ListSshConfigHosts`: stderr-carrying capture errors, lexical cycle set).

Cross-package record: [2026-12-19-supervised-rpi5-probe-exit-status-and-ssh-config](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-probe-exit-status-and-ssh-config.md).
Package records: `tddy-host-service`, `tddy-cli-sessions`.

Covered by `tests/supervised_probes.rs` (config + includes without in-process
canonicalize, missing-file stderr classification, exit-1 decoding with stderr
forwarding and runner-error surfacing, `exit_status_from_code` wait-status byte).
Open measurement: `host_tooling.rs` 542 → 544 production lines (this PR's
re-export adds 2), recorded in
[oversized-file-host-tooling.md](../code-issues/oversized-file-host-tooling.md) —
split deferred, needs operator consent.
