# 2026-12-19 — Decode brokered tmux exit codes and forward stderr

**Type:** Fix

`run_tmux_as_user` rebuilds brokered exit codes as `(code & 0xff) << 8`
(`exit_status_from_code`) and forwards the brokered stderr, so a `tmux
list-sessions` exit-1 with "no server running" on stderr reports
`status.code() == Some(1)` and classifies as an empty session list rather than
"was killed by a signal".

State B lives in [module-layout.md](../module-layout.md) § `tmux.rs` (brokered
runner).

Cross-package record: [2026-12-19-supervised-rpi5-probe-exit-status-and-ssh-config](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-probe-exit-status-and-ssh-config.md).
Sibling package record: `tddy-host-service`.

Covered by `tests/tmux_brokered_output.rs` (exit-1 decodes to `Some(1)` with
"no server running" stderr preserved).
