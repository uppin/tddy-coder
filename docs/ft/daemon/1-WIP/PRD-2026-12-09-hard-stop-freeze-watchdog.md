# A session stuck mid-turn is captured and the operator told — PRD

**Date**: 2026-12-09
**PRD Type**: Feature
**Status**: 🚧 In Progress
**Streak**: `#hard-stop` 4/5

## Affected Features

- Session notifications: an attention notice for a session that has gone quiet mid-turn.
- [Long-running background tasks](../background-tasks.md): a new kept task kind, `capture_agent`.
- Daemon configuration: a new `freeze_watchdog` block.

## Summary

The daemon notices when an agent has stopped making progress in the middle of a turn. A session is flagged when its status is `Running` or `ExecutingTool` and, for `freeze_watchdog.quiet_minutes` (default 50), it has had:

- no hook status report;
- no new terminal output;
- no CPU time used by its processes.

A session waiting for the operator or a prompt is never flagged.

A flagged session is captured once, the same capture a stop takes (`#hard-stop` 2/5), as a `capture_agent` task. The operator gets an attention notification naming the capture. The daemon does not stop the agent. The operator decides whether to Terminate it, and the stop escalates. New activity re-arms the watchdog.

## Background

On 2026-12-06 the frozen agents' event loops stopped about 14 minutes before the first SIGTERM. A capture taken while the agent is stuck shows what it is stuck on.

## Proposed Changes

### What's Changing

- A once-a-minute watchdog over live local sessions.
- `freeze_watchdog: { enabled: true, quiet_minutes: 50 }`.
- The `capture_agent` task kind, and its notification.

### What's Staying the Same

- Nothing is killed or signalled by the watchdog.
- Remote-target sessions are not watched.

## Impact Analysis

### Technical Impact

One `.session.yaml` read, one offset read and one process-tree walk per live session per minute.

### User Impact

The operator hears about a stuck agent within about an hour, with the evidence already captured.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-09-hard-stop-freeze-watchdog.md`.

## Acceptance Criteria

- [ ] A session mid-turn and all quiet for the configured time is captured and an attention notification names the capture.
- [ ] It is captured once per quiet episode, and activity re-arms it.
- [ ] A session waiting for the operator is never flagged.
- [ ] The watchdog never signals the agent.
- [ ] `freeze_watchdog` defaults to enabled and 50 minutes, and both can be changed in daemon YAML.

## References

### Affected Features (Complete List)

- Session notifications, background tasks, daemon config

### Related Documentation

- 2026-12-06 post-mortem review, PR #1167 (§ R5)
