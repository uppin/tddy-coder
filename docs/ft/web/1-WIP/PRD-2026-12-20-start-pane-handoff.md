# The create pane and the PR-stack dialog hand a start off too - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n8 of 8 (branch `feature/start-tab/pane-handoff`)

## Affected Features

- **Primary**: [session-drawer.md](../session-drawer.md) § Create Session / Start progress / Cancel /
  Post-Create — the `/sessions/new` pane hands off on `started`; its inline step list and Cancel move
  to the Progress tab.
- **Related**: [create-session-package.md](../create-session-package.md);
  [prstack-package.md](../prstack-package.md) — the PR-stack "Start session" dialog.

## Summary

The `/sessions/new` pane (CreateSessionPane) and the PR-stack "Start session" dialog
(CreateSessionDialog, which hosts the same pane) hand their streamed start off exactly as the modal
does (n7): on `started` the pane leaves for the start's Progress tab (the dialog closes), the start
row appears, and the branch-conflict and missing-tmux retries move into the tab. The pane's inline
step list and Cancel button are retired — the tab has both. A PR-stack start still binds its work
item to the created session, once the session exists.

## Background

After n7, two of the three ways to start a session would still block in a form until the end. The
operator chose all three to hand off.

## Proposed Changes

### What's Changing

1. `useCreateSessionSubmit`: on `started`, hand the start off (n7's store) with the pane's request,
   label and follow-ups, then call the pane's `onHandedOff`.
2. `/sessions/new`: `onHandedOff` navigates to the start's Progress tab (as the modal's does).
3. CreateSessionDialog: closes on `started`; its `onCreated(sessionId)` (the work-queue binding)
   runs as the hand-off's success follow-up, with the session id.
4. Retired from the pane: the inline `CreateSessionStartProgress` list, the Cancel button, and the
   branch-conflict / missing-tmux prompts after `started` (the tab offers them).

### What's Staying the Same

- Everything before `started`: the form, attachments staging and its progress, refusals.
- The modal (n7) and the Progress tab (n5).

## Impact Analysis

### Technical Impact

`tddy-session-create-web` (`CreateSessionPane.tsx`, `useCreateSessionSubmit.ts`,
`useCreateSessionPaneState.tsx` — 506, over budget, code issue
`packages/tddy-session-create-web/docs/code-issues/oversized-file-use-create-session-pane-state.md`;
this change removes code from it), `CreateSessionDialog.tsx`, `tddy-workqueue-web/src/WorkQueueView.tsx`
(binding on success), `tddy-session-web` (pane wiring).

### User Impact

Every web start behaves the same: a row and a tab at once.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-pane-handoff.md`.

## Acceptance Criteria

- [ ] `/sessions/new` → Create: once `started` arrives the Progress tab opens and the start row shows.
- [ ] The pane no longer shows the inline step list or Cancel.
- [ ] A PR-stack dialog start closes the dialog on `started`, and its work item is bound to the
  session once the start succeeds.
- [ ] Branch-conflict and missing-tmux failures from the pane offer their retry in the tab.

## References

- Streak `#start-tab`: n7 (hand-off store, retry actions), n5 (Progress tab).
