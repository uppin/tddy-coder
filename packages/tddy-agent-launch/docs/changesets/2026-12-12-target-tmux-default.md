# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature

`StartSessionRequest.run_in_tmux` is a tri-state (`google.protobuf.BoolValue`, field 47 — breaking
wire change, operator-approved): `true` runs the agent in tmux, `false` never does, and an unset
choice is the daemon's default — a start naming a target (Coder or SSH) runs in tmux, a start on
this host does not (`#target-tmux-default` 1/2). `start_request_checks.rs` owns the resolution:
`effective_run_in_tmux` resolves the choice (an unset one through `names_a_target`, which reads the
start's target with `session_target_of_proto` — a target proto naming no usable machine names none,
and the start is refused as malformed by `refuse_a_target_combination` before anything is created).
`refuse_a_conflicting_tmux_run_start` evaluates the effective choice: `sandbox`, `sandboxed_codebase`
or a split `codebase_daemon_instance_id` refuses an effectively-tmux start `INVALID_ARGUMENT` naming
the conflict, while an explicit `false` asks for no tmux and is admitted. `cli_branch_starts` passes
the effective choice to `agent_to_launch` (whose target preflight probes tmux for every
effectively-tmux start) and to the host `CliSessionStart.run_in_tmux`. The missing-tmux refusal
(`RemoteLaunchError::TmuxNotOnTarget`) now names tmux and the opt-out: `FAILED_PRECONDITION` "tmux is
not on the target: its login shell finds no `tmux` on its PATH. Pass run_in_tmux = false to run the
agent on the target without tmux"; an unreachable target stays `UNAVAILABLE`. The oversized
`remote_agent_launch.rs` record grew by one production line (the Display arm) — touched, not split;
the deferral in this PR's changeset stands.
