# The call that starts an agent on a target is a recorded remote call - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n2 of 8, standalone (branch `feature/start-tab/launch-call`)

## Affected Features

- **Primary**: [session-agent-roster.md](../session-agent-roster.md) § A start has a deadline —
  `remote_call_activity`, `in_flight_remote_calls`, the deadline error naming the in-flight call.
- **Related**: [project-concept.md](../project-concept.md) § Asynchronous session start —
  `GetSessionStart.remote_calls` and its `outcome` values.
- **Related**: [remote-managed-worktree.md](../remote-managed-worktree.md) § Agent on the target —
  "the agent starts there in an interactive remote shell".

## Summary

On a Coder or SSH target, the start's interactive call — the PTY client that runs `coder ssh …` /
`ssh -t …` with the remote `tmux new-session … ; tmux attach` command — is reported like every other
remote call: as in flight when the PTY is spawned, and as finished with a new outcome `attached`
once the agent is judged started (or `exited` with its code when the agent dies during its startup
window).

## Background

`#coder-start` made every `exec` on a target a recorded remote call (`RecordedShell`), and
`#remote-call-visibility` streamed each call as it runs. The one call that never shows is the slow,
interactive one that creates the agent's tmux session: it is built from `RemoteShell::interactive`
(an argv, not an `exec`) and spawned as a local PTY by the CLI session manager
(`remote_agent_launch.rs:389-407`), so `RecordedShell` never sees it. A 4.5-minute, 28-call Coder
start (2026-12-20) showed its last minutes as a gap: the step was `agent`, no call was in flight,
and the deadline error could not have named what was slow.

The call does not end during the start — it becomes the agent's terminal — so it needs an outcome
that is not an exit: `attached`.

## Proposed Changes

### What's Changing

1. `RecordedShell::interactive` reports the call as started (`RemoteCallSink::started`, with its
   command — the caller's remote command, scrubbed and truncated like every other call), and hands
   back a handle that settles it.
2. A new outcome `attached`: the interactive call's agent was judged started and the call lives on
   as its terminal. In the proto (`StartRemoteCall.Outcome.OUTCOME_ATTACHED`), the remote-shell
   recorder (`RemoteCallOutcome::Attached`) and the start ledger (`"attached"`).
3. The many-call target launch (`launch_on_target`) settles the call after `judge_the_start`:
   `attached` when the agent started, `exited` with the agent's exit code when it ended inside its
   startup window, `unreachable` when the PTY could not be spawned.
4. Consequences, with no further change: the call appears in `in_flight_remote_calls` while the
   agent starts, in `remote_calls` afterwards, in the start's stream (`remote_call_activity` then
   `remote_call`), and a start that overruns its deadline during it names it.

### What's Staying the Same

- The one-call host-script launch (it already records its single `exec`).
- The local (non-target) launch, terminal tabs and resume.
- Outcomes and fields of every other call.

## Impact Analysis

### Technical Impact

- `tddy-remote-shell` (`recorded.rs`), `tddy-service` (`session.proto` outcome enum),
  `tddy-agent-launch` (`remote_agent_launch.rs`, `cli_session_worktree.rs` `ProgressCalls`),
  `tddy-tool-engine` (`start_ledger/remote_calls.rs`, `progress_fold.rs`).
- `remote_agent_launch.rs` is over its length budget (code issue
  `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md`): the
  settling logic goes in a new module, `launch_on_target` gains no parameter.

### User Impact

`GetSessionStart` and the start's stream show the agent's launch call; consumers that switch on the
outcome must accept `attached`.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-launch-call.md`.

## Acceptance Criteria

- [ ] A start on a target streams `remote_call_activity started` for the launch call, naming the
  host and the remote tmux command, before the agent is judged started.
- [ ] Once the agent starts, the stream carries a `remote_call` for it with outcome `attached` and
  its duration; `GetSessionStart` lists it in `remote_calls` with `"outcome": "attached"`.
- [ ] An agent that exits inside its startup window ends the call `exited` with that exit code.
- [ ] While the agent is starting, `GetSessionStart.in_flight_remote_calls` holds the launch call.
- [ ] No credential reaches the recorded command.

## References

- Streak `#start-tab` (standalone node; n1's start log renders the call like any other).
- `docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md`.
