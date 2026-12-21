# 2026-12-21 — The call that starts an agent on a target is a recorded remote call

**Type:** Feature

PR [#1272](https://github.com/uppin/tddy-coder/pull/1272) (`#start-tab` 2/8, standalone, base `master`).

On a Coder or SSH target, the interactive PTY call that starts the agent was the one start call
`RecordedShell` never saw, so the slowest part of a target start showed no call in flight and a
deadline error could not name it. The call is now recorded like every other: `RemoteShell::interactive_call`
hands back the `InteractiveCommand` and, from a recording shell, an `InteractiveCall` told as
started with its scrubbed command; `RecordedShell` and `PinnedAgentShell` record it, and
`launch_on_target` settles it after `judge_the_start` through the new
`remote_agent_launch/launch_call.rs` (`settle_launch_call`, at most two calls in `launch_on_target`).
The outcome is the new `RemoteCallOutcome::Attached` — on the wire as
`StartRemoteCall.Outcome.OUTCOME_ATTACHED = 4`, in `ProgressCalls`, in the start ledger
(`"attached"`, no exit code, out of the in-flight list) and in the start log's ended line — when the
agent outlived its startup window; `Exited` with the agent's exit code when it died inside the
window; `Unreachable` when the PTY client could not be spawned or the agent never started. An
unsettled `InteractiveCall` reports nothing. The one-call host-script launch was already a recorded
`exec`; an acceptance test pins that it ends `Exited` 0, not `Attached`.

Recorded commands no longer carry a secret variable's value: `scrub_credentials`
(`tddy-remote-shell/src/redact.rs`) masks the value of every assignment whose name contains
`TOKEN`, `SECRET`, `PASSWORD` or `PASSPHRASE`, or ends in `KEY`, in the bare, quoted and
login-shell-escaped forms, keeping the name. This covers `exec`, streamed and interactive calls
alike, since every recorded call goes through `command_head`.

Code issues re-measured at the wrap (records kept, none closed): `remote_agent_launch.rs` is
697 → 719 production lines (counted to `mod tests`; the record's own method) — the settling logic
lives in the new 36-line `launch_call.rs` module and the oversized file stays, per the changeset's
Prerequisites; `cli_session_worktree.rs` is 667 → 668 production lines (one `Attached` arm in
`ProgressCalls::report`); `launch_on_target`'s parameter count is unchanged and its complexity
record stays open on that count. The `docs/dev/todo/` entry this PR added,
`2026-12-20-session-token-in-target-argv.md` (the token still travels in the target command's argv,
visible in the target's process list), stays open: recording masks it, sending it differently is a
separate change. Every Prerequisites entry was ⚠ DURING and none was resolved here, so no backlog
entry was deleted.

Package entries: [tddy-remote-shell](../../packages/tddy-remote-shell/docs/changesets/2026-12-21-start-tab-launch-call.md),
[tddy-agent-launch](../../packages/tddy-agent-launch/docs/changesets/2026-12-21-start-tab-launch-call.md),
[tddy-tool-engine](../../packages/tddy-tool-engine/docs/changesets/2026-12-21-start-tab-launch-call.md),
[tddy-service](../../packages/tddy-service/docs/changesets/2026-12-21-start-tab-launch-call.md).

Feature documentation: [session-agent-roster.md](../../ft/daemon/session-agent-roster.md) (the launch
call in the start's stream) and [project-concept.md](../../ft/daemon/project-concept.md) (the
`attached` outcome and secret-assignment masking in `remote_calls`).
