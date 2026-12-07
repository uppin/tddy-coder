# A session listing says how live a session is — PRD

**Date**: 2026-12-07
**PRD Type**: Requirement Update
**Status**: 🚧 In Progress
**Streak**: `#live-truth` 3/5

## Affected Features

- [Session liveness](../session-liveness.md): § Summary, § The rule, § A daemon restart, § Who reads it. This **supersedes** the shipped rule that a detach watcher holds an unreachable tmux session live for up to 15 minutes.
- [Session branch conflict](../session-branch-conflict.md): which sessions own their branch.

## Summary

`SessionEntry` gains `liveness`, which takes one of four values:

| `liveness` | When |
|---|---|
| `LIVE` | The daemon holds the session's agent: a terminal, a sandbox runner, a tab jail or a process tab, or a detach watcher whose last probe found the tmux session **alive**. |
| `UNREACHABLE` | A detach watcher holds the session but cannot ask its location (Coder down, vault locked, transport refused). Its agent may run; nobody can tell. |
| `WAS_LIVE` | Not held. Its run is recorded `running` (`#live-truth` 1/5): it was running when the daemon stopped, or its client left without a confirmed end. |
| `STOPPED` | Everything else: its run is recorded ended, or it has no record. |

`is_active` is true exactly for `LIVE`. **"Cannot be asked" is never "live."**

## Background

The operator's sessions drawer showed sessions as live because the daemon had held them live while it could not reach their Coder workspace. One of them had ended hours earlier. The operator decided (2026-12-07) that:

1. only sessions that are really live appear live;
2. sessions whose connection cannot be confirmed show a "broken connection" state next to the active ones;
3. sessions that were live before a shutdown show as was-live and reactivate on click.

## Proposed Changes

### What's Changing

- **The detach watcher keeps two sets:**
  - **held-alive**, for a session whose last probe answered alive;
  - **unreachable**, for a session whose last probe could not be asked.

  How each event moves a session between them:

  | Event | Result |
  |---|---|
  | The startup re-attach hands over an unreachable target | the session starts **unreachable** |
  | A client exit whose probe errored | the session starts **unreachable** |
  | A probe answers alive | the session moves to **held-alive** |
  | A probe answers gone | the agent is ended, as today |
  | A probe fails | the session moves to **unreachable** |

  The watcher keeps probing on its backoff, with no time limit. The 15-minute hold-release grace no longer exists, because an unreachable session is no longer held live.
- **The listing.**
  - `live_agent_sessions` counts held-alive only.
  - A new `unreachable_agent_sessions` reports the rest.
  - The session reader derives `liveness` from those sets plus the run record.
- **Consumers that must not act on a possibly-running agent treat `UNREACHABLE` as running:**
  - branch ownership (a start that would take its branch is refused);
  - the project soft-delete refusal.

  The display, the project-home `running` answer and the orchestrator tools read `LIVE` only.
- **The proto.** `enum SessionLiveness`, and `SessionEntry.liveness = 46`. It is forwarded unchanged across peer daemons.

### What's Staying the Same

- What a probe does, and what ends an agent.
- `is_active` keeps its name and type. It is now strictly `LIVE`.

## Impact Analysis

- **Technical:** `tddy-cli-sessions` (the watcher sets), `tddy-session-activity` (the reader), `tddy-agent-launch` (the live-set assembly and branch ownership), `tddy-service` (proto), and `tddy-daemon-kernel` (`LiveSessions`, if the may-run set lives there).
- **User:** see `#live-truth` 4/5 for the drawer. A session on a Coder workspace that is down reads as not live within one probe.

## Acceptance Criteria

- [ ] A restarted daemon lists an unreachable target session `UNREACHABLE` with `is_active: false`.
- [ ] Once its target answers alive, it lists `LIVE`.
- [ ] A session whose tmux client dropped and whose probe errored lists `UNREACHABLE`, and does not list `LIVE` for the grace window.
- [ ] A session recorded `running` that nothing holds after a restart lists `WAS_LIVE`.
- [ ] A session recorded `ended`, or with no record, that nothing holds lists `STOPPED`.
- [ ] A start on the branch of an `UNREACHABLE` session is refused as a branch conflict.

## References

- [`2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md`](../../../dev/todo/2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md), resolved here, with 1/5.
- `docs/dev/changesets/2026-11-25-target-reconnect-tmux-location-port.md` (the rule this supersedes).
