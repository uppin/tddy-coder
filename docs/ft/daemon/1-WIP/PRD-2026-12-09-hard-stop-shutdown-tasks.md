# Shutdown gives every agent its stop, and waits for it — PRD

**Date**: 2026-12-09
**PRD Type**: Bug fix
**Status**: 🚧 In Progress
**Streak**: `#hard-stop` 3/5

## Affected Features

- Daemon shutdown (`SIGTERM` to `tddy-daemon`, a unit stop, a Desktop quit).
- [Long-running background tasks](../background-tasks.md): termination tasks labelled `stop_cause = shutdown`.
- Installed units and `supervisor.yaml.production`.

## Summary

When the daemon shuts down, it now stops each of its agents the way a Terminate does. It starts a termination task for every agent that dies with the daemon, waits for all of them, and only then stops the rest (terminals, jails). An agent that honours SIGTERM gets to finish its own shutdown. A frozen one is captured and killed after its grace. tmux-run agents are left running, as today, so the next start re-attaches them.

## Background

Today a shutdown kills every PTY agent instantly: SIGTERM and SIGKILL are sent back to back. The operator decided (2026-12-09) that shutdown should issue termination tasks and wait for them.

## Proposed Changes

### What's Changing

- A termination phase first in shutdown, with progress logged every 5 s.
- The Desktop quit deadline becomes grace + capture budget + 10 s, which is 50 s by default, up from 10 s. `#hard-stop` 5/5 replaces it with a dialog.
- `supervisor.yaml.production` `shutdown_grace_secs: 55`, and unit `TimeoutStopSec=70`.

### What's Staying the Same

- tmux-run agents survive a shutdown.
- Bash terminals, jails and workspace jails are stopped as before, after the termination phase.

## Impact Analysis

### Technical Impact

A shutdown with a frozen agent takes up to grace + capture budget. Unit and supervisor timeouts are raised to match.

### User Impact

Agents shut down cleanly on a quit. A frozen agent no longer outlives it, and its capture is kept.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-09-hard-stop-shutdown-tasks.md`.

## Acceptance Criteria

- [ ] An agent that handles SIGTERM finishes its handler at shutdown before anything is killed.
- [ ] An agent that ignores SIGTERM is killed once the grace has passed, and shutdown waits for that.
- [ ] A tmux-run agent is still running after shutdown.
- [ ] Every shutdown termination is a task labelled `stop_cause = shutdown`.
- [ ] Desktop's quit deadline covers the grace and the capture budget.

## References

### Affected Features (Complete List)

- Daemon shutdown, Desktop quit, `install`, `supervisor.yaml.production`, `scripts/package-deb.sh`

### Related Documentation

- `#hard-stop` 1/5 (termination task), 5/5 (quit dialog)
