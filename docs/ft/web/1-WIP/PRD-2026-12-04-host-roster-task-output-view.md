# A task's output view follows its log live, pages back and jumps to the tail - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 2/10 (`feature/host-roster/task-output-view`)

## Affected Features

- [docs/ft/daemon/background-tasks.md](../../daemon/background-tasks.md) — § web Tasks screen
- [docs/ft/web/web-terminal.md](../web-terminal.md) — unaffected; byte/PTY channels keep their view

## Summary

A reusable **TaskLogView** shows a task's line log: it opens at the tail, follows new lines live,
loads earlier lines on demand ("Load earlier"), marks stderr lines, shows the task's state and exit
code when it ends, and offers "Jump to latest" when the reader has scrolled away. The Tasks screen uses
it for log channels; the hosts roster (n10) reuses it for a running start/stop.

## Background

`TaskChannelOutput` streams a whole byte ring into a terminal widget — fine for PTY output, wrong for
a long, line-oriented host build log that can exceed the ring and must be paged.

## Proposed Changes

### What's Changing

- `tddy-workspace-web/src/tasks/TaskLogView.tsx` (+ `useTaskLog` hook): initial `ReadTaskOutput`
  tail, `WatchTask{from_offset}` follow, `ReadTaskOutput{from_offset, limit}` paging backwards, a
  bounded in-memory window (older lines dropped from the DOM, re-loadable).
- `TaskOutputPane` renders `TaskLogView` for a log channel; other channels unchanged.
- Storybook stories (running, finished ok, failed with stderr, empty, long log) and Cypress component
  specs with an in-memory RPC backend.

### What's Staying the Same

PTY/byte channel rendering, the task list, routes.

## Impact Analysis

### Technical Impact

`tddy-workspace-web`, `tddy-storybook`; consumes n1's proto surface only.

### User Impact

Task output for long-running tasks is readable and navigable; nothing else changes.

## Implementation Plan

One PR: hook + component + pane switch + stories + specs.

## Acceptance Criteria

- [ ] Opening a running task shows its last lines and then each new line as it arrives.
- [ ] "Load earlier" prepends the previous page and keeps the reader's place.
- [ ] Stderr lines are visually marked; the end state shows "exited 0" / "failed: <message>".
- [ ] Scrolling up stops auto-follow and shows "Jump to latest", which resumes it.
- [ ] The Tasks screen shows `TaskLogView` for a log channel and the terminal view for a PTY channel.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-task-output-view.md` (changeset)
