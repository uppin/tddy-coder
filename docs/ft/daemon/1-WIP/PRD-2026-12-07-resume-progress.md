# A resume reports its progress — PRD

**Date**: 2026-12-07
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#live-truth` 2/5

## Affected Features

- [Claude CLI session](../claude-cli-session.md) § Resume, and the other CLI harness resumes that share the path.
- [Session liveness](../session-liveness.md) § Resume restores the roster.
- Web: the Resume toast over a stopped session's Agent tab (`docs/ft/web/session-terminal-tabs.md`, dormant Agent tab).

## Summary

A resume can be streamed. The new `StreamResumeSession` reports each slow step as it begins and ends:
- re-attaching the agent's tmux session;
- placing the session's files;
- launching the agent;
- on a target, every remote call it makes, with keep-alives while a call runs.

It ends with the same `ResumeSessionResponse` the unary call returns.

A **re-attach-only** mode tries only to re-attach a tmux session that lives, and never relaunches an agent. The project main's ensure gets the same streaming twin.

The Resume toast over a stopped session shows those steps while the resume runs.

## Background

A Coder-target resume takes about 2 minutes, roughly 25 `coder ssh` round trips, and the UI shows only a spinner ([todo](../../../dev/todo/2026-11-22-coder-target-resume-shows-no-progress.md)). A session start already streams the same kind of progress (`StreamStartSession`, `StartPhase`, `StartRemoteCall`), and the operator asked for a Resume toast that shows its progress (`#live-truth`).

## Proposed Changes

### What's Changing

- **`rpc StreamResumeSession(StreamResumeSessionRequest) returns (stream ResumeSessionEvent)`.**
  - The request is `session_token`, `session_id` and a `mode`.
    - `RESUME_MODE_RESUME` (the default) does today's resume: it re-attaches when the tmux session lives, and relaunches otherwise.
    - `RESUME_MODE_REATTACH_ONLY` re-attaches or fails with `FAILED_PRECONDITION` naming why. It never relaunches the agent.
  - Events are `phase` (`StartPhase`), `keep_alive`, `remote_call`, `remote_call_activity`, then exactly one `result` (`ResumeSessionResponse`). A failure terminates the stream with the error.
  - `StartPhase.Step` gains `STEP_REATTACH` and `STEP_SESSION_FILES`.
- **`rpc StreamEnsureProjectHomeSession(EnsureProjectHomeSessionRequest) returns (stream EnsureProjectHomeSessionEvent)`.** It carries the same progress events, plus `STEP_WORKTREE` while the home worktree fast-forwards, and ends with one `EnsureProjectHomeSessionResponse`.
- **The daemon's resume path takes a progress sink.** It is the one a start uses (`AttachmentProgressSink`). The unary calls pass a discarding one, so their behaviour is unchanged.
- **Web.**
  - `Toast` (`tddy-ui-web`) gains a progress slot.
  - The stopped Agent tab's Resume runs the streamed resume, and the toast lists the steps: each step's state, the running step's elapsed time, and the remote call in flight.
  - A failure shows in the toast as before.

### What's Staying the Same

- The unary `ResumeSession` and `EnsureProjectHomeSession`, which non-interactive callers and the orchestrator tools keep using.
- What a resume does, and its single-flight claim.

## Impact Analysis

- **Technical:** `tddy-service` (proto), `tddy-agent-launch` (resume and ensure-home take the sink), `tddy-session-lifecycle` or `tddy-daemon-rpc` (the streaming handlers), and `tddy-ui-web` and `tddy-session-web` (the toast).
- **User:** a long resume reads as in flight, step by step, with no double-click guesswork.

## Acceptance Criteria

- [ ] A streamed resume of a stopped session emits `REATTACH`, `SESSION_FILES` and `AGENT` begin/end phases, then one result equal to the unary call's.
- [ ] A streamed resume of a target session emits one `remote_call` per remote command it ran.
- [ ] `REATTACH_ONLY` on a session whose tmux session is gone fails `FAILED_PRECONDITION` and launches no agent.
- [ ] A streamed project-home ensure of a stopped main emits `WORKTREE` and the resume phases, then `outcome: "resumed"`.
- [ ] The stopped Agent tab's Resume toast lists the steps as they arrive and keeps the error on failure.

## References

- [`2026-11-22-coder-target-resume-shows-no-progress.md`](../../../dev/todo/2026-11-22-coder-target-resume-shows-no-progress.md), resolved here (the "visible" half; the batching half stays open).
- `packages/tddy-service/docs/start-session-phases.md`.
