# A frozen agent is captured before it is killed — PRD

**Date**: 2026-12-09
**PRD Type**: Feature
**Status**: 🚧 In Progress
**Streak**: `#hard-stop` 2/5

## Affected Features

- Session stop's termination task (`#hard-stop` 1/5): a capture step before the SIGKILL.
- Session notifications: an AttentionRequired notice for a captured agent.
- Daemon configuration: `session_stop.capture_budget_secs`.

## Summary

When a stopped agent is still alive after its grace, the daemon records what it was doing before killing it:

- **The agent process itself, in depth.**
  - macOS: a 3-second `sample` of every thread's stack, plus `footprint` and `vmmap --summary`.
  - Linux: `/proc` status, scheduler state, wait channel and kernel stack, for the process and for each of its threads.
- **Every process in its tree**, one `ps` line each (state, wait channel, resident memory, elapsed time, command).

The capture lands in `<session>/artifacts/freeze-captures/<UTC time>-stop-grace-expired/`, with a `summary.json` listing each tool's outcome. The operator learns where it is from:

- the termination task's log;
- the daemon log;
- the stop's answer (`capture_path`);
- an attention notification.

The capture is bounded (default 10 s) and never stops the kill from happening.

## Background

The 2026-12-06 review concluded that what the frozen cursor-agents were doing is undetermined, because nobody took a `sample`, `footprint` or `vmmap` before the kills. Its top missing item was "M1: forensics before the kill".

## Proposed Changes

### What's Changing

- A capture step between "grace expired" and SIGKILL in every termination task.
- `session_stop.capture_budget_secs` (default 10).
- `SignalSessionResponse.capture_path`.
- An attention notification naming the capture.

### What's Staying the Same

- An agent that exits on SIGTERM is never captured.
- The grace and which stops escalate (`#hard-stop` 1/5).
- Captures are files on disk. Viewing them on the web is a future enhancement.

## Impact Analysis

### Technical Impact

- A frozen agent's stop takes up to `grace + capture budget` (default 40 s).
- A capture tool that cannot inspect the process (for example `sample` against an agent of another OS user) records its error, and the kill goes ahead.

### User Impact

The next freeze can be investigated from its capture instead of guessed at.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-09-hard-stop-freeze-capture.md`.

## Acceptance Criteria

- [ ] An agent alive after its grace is captured, then killed. The capture directory holds each tool's output and `summary.json`.
- [ ] The stop's answer, the task log and an attention notification name the capture directory.
- [ ] A capture tool that hangs is cut at its timeout. The whole capture stays within its budget.
- [ ] Cancelling the termination task during a capture kills the agent at once.
- [ ] An agent that exits on SIGTERM leaves no capture.

## References

### Affected Features (Complete List)

- `docs/ft/daemon/background-tasks.md` (termination task log lines)
- Session notifications

### Related Documentation

- 2026-12-06 post-mortem review, PR #1167 (§ M1)
