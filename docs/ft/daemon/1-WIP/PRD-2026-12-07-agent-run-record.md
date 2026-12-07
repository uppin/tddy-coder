# A session's agent run is recorded durably — PRD

**Date**: 2026-12-07
**PRD Type**: Bug Fix
**Status**: 🚧 In Progress
**Streak**: `#live-truth` 1/5

## Affected Features

- [Session liveness](../session-liveness.md): § A daemon restart, § Closing a session, § Known limitations.
- [Session notifications](../session-notifications.md): the agent-end announcement gains a cause.

## Summary

Every session gets a durable record of its agent's run: **running** from the moment its main agent starts or resumes, and **ended** (with the time and outcome) once its end is confirmed. A daemon shutdown does not end a run, so a session that was running when the daemon stopped (gracefully or by a crash) still reads as running afterwards. The startup and lazy re-attach skip a session whose run is recorded ended, or whose close removed its worktree. A close never hands the client it cancelled to a detach watcher.

## Background

On 2026-12-07, a Tddy Desktop restart left every Coder-target session handed to a detach watcher and listed live. That included `01a24ef9`, whose agent the daemon had confirmed ended at 09:05. The only proof of that end was an in-memory `AgentEnd` broadcast, which the restart wiped. `.session.yaml` `status` is always `active`, and nothing else on disk says whether an agent ended. See [the investigation](../../../dev/todo/2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md).

## Proposed Changes

### What's Changing

- **A per-session run record.** It is the file `agent-run` beside `.session.yaml`:
  - It holds `running <rfc3339>` or `ended <rfc3339> <outcome>`.
  - It is a file, not a yaml field, because `SessionMetadata` refuses unknown fields, so an older daemon could no longer read the record. This is the same reason `worktree-removed` is a file.
- **Written by the daemon from the agent's own lifecycle:**
  - `running` when a main agent terminal starts, resumes or is re-attached.
  - `ended` when its end is confirmed: its process exited, its tmux session is gone, or the person stopped, deleted or closed it.
  - An end confirmed while the run is still recorded `running` also stamps `.session.yaml` `updated_at` with the end time, so the drawer's "most recently stopped" order holds.
- **The shutdown is not an end.** Agents cancelled by the daemon's own shutdown (`kill_all`) are announced with cause `shutdown`, and their record stays `running`.
- **The re-attach reads the record.** At startup and on the lazy path, a session whose run is recorded `ended`, or that carries `worktree-removed`, is skipped with a named reason (`its agent is recorded as ended`, `it was closed`). Nothing is probed for it. A session with no record (written by a daemon that predates this change) is treated as today: probed.
- **A close does not resurrect.** When a close stops what holds a session's worktree, the client it cancels is not handed to a detach watcher, whether or not the target can be asked.

### What's Staying the Same

- `is_active` and the drawer. Liveness states are `#live-truth` 3/5.
- `.session.yaml` `status`, which stays as it is.
- The detach watcher's probing, backoff and grace.
- Re-attaching a tmux session that is alive. Sandboxed and `tool` sessions are not recorded (see Boundaries in the changeset).

## Impact Analysis

### Technical Impact

- `tddy-changeset` gains the record module.
- `tddy-cli-sessions` gains an `agent_starts()` broadcast, and an `AgentEnd` cause in place of the one-size end.
- `tddy-session-lifecycle` gains the forwarder that writes the record, and the skip in both re-attach paths.
- The close's stop path stops without holding.
- `tddy-daemon` wires the forwarder next to `forward_agent_ends`.

### User Impact

A session whose agent ended stays ended across a restart: it is not probed, and not held live while its target is down. The first daemon start after the upgrade has no records, and behaves as today.

## Acceptance Criteria

- [ ] A started session's directory records `running`. Its end records `ended` with the outcome and stamps `updated_at`.
- [ ] A shutdown leaves every running session recorded `running`.
- [ ] A restarted daemon does not probe or hold a target session whose run is recorded `ended`, and logs `its agent is recorded as ended`.
- [ ] A restarted daemon does not probe or hold a session carrying `worktree-removed`, and logs `it was closed`.
- [ ] A close against an unreachable target leaves no detach watcher holding the session.
- [ ] A session with no `agent-run` file re-attaches exactly as before.

## References

- [`2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md`](../../../dev/todo/2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md), resolved across `#live-truth` 1/5 and 3/5.
- [`2026-11-24-session-stop-time-not-recorded.md`](../../../dev/todo/2026-11-24-session-stop-time-not-recorded.md), resolved here.
