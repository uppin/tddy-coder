# The new-session modal hands a start off to its Progress tab - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n7 of 8 (branch `feature/start-tab/modal-handoff`)

## Affected Features

- **Primary**: [create-session-package.md](../create-session-package.md) § New session modal — the
  modal starts streamed and closes as soon as the start has a task.
- **Related**: [session-drawer.md](../session-drawer.md) § New session modal; 
  [session-terminal-tabs.md](../session-terminal-tabs.md) § "A Shell start opens its tab itself".

## Summary

The project "+" modal (NewSessionModal) starts through `StreamStartSession` instead of the unary
`StartSession`. As soon as the daemon names the start's task (`started`), the modal closes, the start
appears in the list (`addOptimisticStart`), and the browser opens the start's Progress tab. The
browser keeps its request: when the start then fails with a branch conflict or a missing tmux on the
target, the Progress tab offers the same retry the modal offers today, and a retry is a new start
handed off the same way. A Shell start opens its Bash/tmux tab once the session is ready.

## Background

Today the modal's unary start blocks, showing "Starting…", for the whole start — 4.5 minutes on a
Coder target — with no progress, no cancel, and the session appearing only at the end. Errors that
are refusals of the request (validation, an unknown project) still arrive before `started` and keep
the modal open, as now.

## Proposed Changes

### What's Changing

1. `useNewSessionModalStart` streams the start. Before `started`: the modal stays open with
   "Starting…" and any refusal is shown under the box (unchanged). On `started`: `onHandedOff`.
2. A screen-level **hand-off store** (`HandedOffStarts`, `useHandOffStart()`): holds, per handed-off
   start, its request, label, project, the stream it keeps draining, and a follow-up to run on
   success. It ends with the stream's result or error.
3. On `started` the screen: adds the optimistic start row, closes the modal, navigates to the
   start's Progress tab.
4. Follow-up on success: a Shell start opens its terminal tab (as the modal does today) once the
   session is ready.
5. Retry prompts in the Progress tab, for a start this browser handed off and still holds the request
   of: branch already exists → "Use the existing branch" (re-submits with the branch reused); tmux
   missing on the target → "Start without tmux". Other viewers (or after a reload) see only the
   error.

### What's Staying the Same

- The modal's kinds, fields, validation, refusal display and passphrase prompt before `started`.
- The Progress tab itself (n5).

## Impact Analysis

### Technical Impact

`tddy-session-create-web` (`useNewSessionModalStart.ts`, `NewSessionModal.tsx` — 502 lines, change
kept to the hook; TODO `docs/dev/todo/2026-12-10-new-session-modal-over-500-lines.md`), a hand-off
store and retry actions in `tddy-session-web`.

### User Impact

The modal closes in about a second; the start is visible and cancellable while it runs.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-modal-handoff.md`.

## Acceptance Criteria

- [ ] Start in the modal → the modal closes once `started` arrives, the list shows the start row, and
  the Progress tab is open.
- [ ] A refusal before `started` keeps the modal open with the error (unchanged).
- [ ] A Shell start opens its terminal tab when the session is ready.
- [ ] A branch-conflict failure offers "Use the existing branch" in the tab; choosing it starts again
  and hands off the new start.
- [ ] A missing-tmux failure offers "Start without tmux" in the tab.

## References

- Streak `#start-tab`: n5 (Progress tab, failure-actions slot), n4 (optimistic start); n8 reuses the
  hand-off store.
