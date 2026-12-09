# Quitting Tddy Desktop shows the agents it is stopping — PRD

**Date**: 2026-12-09
**PRD Type**: Feature
**Status**: 🚧 In Progress
**Streak**: `#hard-stop` 5/5

## Affected Features

- [Tddy Desktop (Tauri)](../tddy-desktop-tauri.md): the quit.

## Summary

When Tddy Desktop quits while agents are running, it shows a **shutdown dialog** until every agent has been stopped. The dialog has:

- a progress bar, and "N of M agents stopped";
- the agents still being stopped, in an expandable list. Each entry shows the session and its current step: waiting for it to exit, capturing it, killed;
- **Force quit**, which kills every remaining agent at once and exits. Pressing Cmd+Q again does the same.

The app exits by itself as soon as every agent has stopped. A quit with no running agent is immediate and shows nothing.

## Background

`#hard-stop` 3/5 makes a quit give every agent its SIGTERM grace (default 30 s) and capture a frozen one. That makes a quit with a frozen agent take up to about 40 s. The operator decided (2026-12-09) to show that wait in a dialog with progress, the tasks remaining and Force quit.

## Proposed Changes

### What's Changing

- The quit no longer blocks the window while it waits.
- The dialog, and Force quit (SIGKILL now, then exit).

### What's Staying the Same

- Which agents are stopped. tmux-run agents keep running.
- The grace and the capture.

## Impact Analysis

### Technical Impact

The quit runs off the UI thread. An outer deadline still bounds it.

### User Impact

The operator sees why a quit is taking time and can cut it short.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-09-hard-stop-quit-dialog.md`.

## Acceptance Criteria

- [ ] A quit with running agents shows the dialog: progress, the remaining count and an expandable list. It exits once all of them have stopped.
- [ ] Force quit kills every remaining agent at once and exits. So does a second Cmd+Q.
- [ ] A quit with no running agent exits at once, without the dialog.
- [ ] A SIGTERM to the app goes through the same flow.

## References

### Affected Features (Complete List)

- `docs/ft/desktop/tddy-desktop-tauri.md`

### Related Documentation

- `#hard-stop` 1/5 (termination task, cancel = kill now), 3/5 (shutdown terminations)
