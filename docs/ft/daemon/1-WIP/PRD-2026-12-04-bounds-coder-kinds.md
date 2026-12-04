# A stopped Coder workspace is named as stopped, and followers stop hammering it - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 10/14 (`feature/bounds/coder-kinds`)

## Affected Features

- [docs/ft/daemon/session-liveness.md](../session-liveness.md) — the detach watcher's backoff
- [docs/ft/daemon/claude-cli-session.md](../claude-cli-session.md), [cursor-cli-session.md](../cursor-cli-session.md), [muse-cli-session.md](../muse-cli-session.md) — target-machine hook and transcript followers

## Summary

`RemoteShellError::Unreachable` gains a **kind**: `WorkspaceStopped`, `AuthExpired`,
`VersionMismatch` or `Transport`, classified from what the `coder` CLI printed. The first three are
**terminal**: retrying soon cannot succeed. The transcript follower, which today runs `coder ssh` every
500 ms with no backoff and no log line against an unreachable target, backs off with `tddy-limits`'
`Backoff`; the hook-log follower and the tmux detach watcher jump straight to their cap on a terminal
kind and log the kind once per transition. Parked followers and watchers are a visible limit
(`coder.parked_followers`).

## Background

51 h of Desktop log: 10.4k `coder ssh` failures ("workspace must be started", version mismatches,
expired sessions) against `remote-dev`, `remote-big`, `bazel`, each a fresh `coder` process. Nothing
classifies the failure, so every caller treats a stopped workspace like a network blip.

**Out of this streak** (operator, 2026-12-04): a per-workspace circuit breaker shared by all callers,
and closing it from the workspace's real state, wait for `#host-roster` (#1122 Coder lifecycle, #1123
roster live state) — recorded as `docs/dev/todo/2026-12-04-coder-breaker-follows-host-roster-state.md`.

## Proposed Changes

### What's Changing

- `tddy-remote-shell`: `UnreachableKind` + classification of the CLI's words; `Unreachable { kind, detail }`.
- `tddy-agent-launch`: `follow_polling` backs off on errors (instead of swallowing them every 500 ms),
  parks at its cap on a terminal kind; `follow` parks at its cap on a terminal kind; one log line per
  kind transition.
- `tddy-cli-sessions`: `WatchBackoff` jumps to its cap on a terminal kind.

### What's Staying the Same

- `coder ssh` invocation, deadlines, the 15-min unreachable grace, the startup liveness probe.
- Followers still resume on their own once the target answers again (at the cap's cadence).

## Impact Analysis

### Technical Impact

Three crates; no proto change. A stopped workspace costs one `coder ssh` per follower per cap (≤ 10 min)
instead of up to two per second.

### User Impact

Logs say why a target is unreachable (stopped / sign in again / CLI version) once, not every probe.

## Implementation Plan

One PR: classification with unit tests, then each caller with tests over a scripted shell double and paused time.

## Acceptance Criteria

- [ ] "workspace must be started", an expired-session message and a client/server version mismatch are classified as their kinds; anything else is `Transport`.
- [ ] A transcript follower against an unreachable target probes with growing delays (500 ms doubling to its cap), not every 500 ms.
- [ ] A follower or watcher whose target is a stopped workspace waits its full cap between probes and logs the kind once.
- [ ] When the target answers again the follower resumes and its delay resets.
- [ ] Parked followers are counted on `coder.parked_followers`.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-coder-kinds.md` (changeset)
