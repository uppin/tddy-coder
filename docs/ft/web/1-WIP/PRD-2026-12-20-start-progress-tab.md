# Opening a starting session shows its Progress tab - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n5 of 8 (branch `feature/start-tab/progress-tab`)

## Affected Features

- **Primary**: [session-terminal-tabs.md](../session-terminal-tabs.md) — a Progress tab for a session
  that is still starting, closing itself when the agent is ready.
- **Related**: [session-drawer.md](../session-drawer.md) § Routing, § Start progress — a start row
  opens `/sessions/start/<taskId>?host=<daemon>`; the step list now also lives in the tab.

## Summary

Clicking a start row opens the start's view at `/sessions/start/<taskId>?host=<daemonInstanceId>`. It
has a tab strip with a **Progress** tab (active) and a disabled **Agent** tab ("appears when the
session is ready"). The Progress tab shows the step list (Cloning repository, Unlocking SSH key,
Worktree, Semantic index, Agent — running / done / failed, with clone percentage) folded from the
start task's tagged log lines, and below it every log line of the start (each remote call as it
runs, its stderr, the error), followed live. It has **Cancel** while the start runs, the SSH-key
passphrase prompt while the start waits for one, and the error with **Dismiss** when it failed or
was cancelled. When the start succeeds, the view switches to the session (`/sessions/<sessionId>`)
with its Agent tab active: the Progress tab is gone. Everything is read from the host that runs the
start, so a start held by a peer daemon works the same.

## Background

The operator's words: "When the user goes to the session, she would see the progress lines if i.e.
the clone is in progress or worktree is being set up. It would be a tab in the session that would
auto-close when the session is done readying. Agent would appear in the tab when it's ready." n1
made the start task's log the record; n4 lists starts; this node opens one.

## Proposed Changes

### What's Changing

1. Route: `sessionsDrawerPathForStart(taskId, daemonInstanceId)` →
   `/sessions/start/<taskId>?host=<daemonInstanceId>`; `parseSessionsDrawerStart(path)`. A start row
   navigates there.
2. `SessionStartView` (rendered by the detail pane for that route): header (label, host), tab strip
   — `Progress` (`sessions-start-tab-progress`) and a disabled `Agent` placeholder — and the
   Progress pane.
3. Progress pane:
   - steps: `startProgressFromLog(lines)` folds `start.step` / `start.clone` / `start.end` tagged
     lines into the existing `StartProgressState`, rendered with `CreateSessionStartProgress`;
   - lines: the start task's log (`TaskLogLines`, `useTaskLog({taskId, daemonInstanceId})`), live;
   - Cancel (running): `TaskService.CancelTask` on the start's host;
   - passphrase: `StartPassphrasePrompt` for the start's host while the `key_unlock` step runs;
   - failure: the error and Dismiss (`DismissSessionStart`, as the row's ×); a slot for actions an
     entry point offers on failure (n6 puts its retry prompts there).
4. Ready: when the task ends `succeeded` (its `start.end` line, or `GetTask` `result_json.session_id`)
   the view navigates to `/sessions/<sessionId>` (replacing the history entry), the session is
   selected and attached on the start's host, and its Agent tab is active.
5. A start the drawer no longer lists and whose task the host no longer holds shows "This start is
   no longer known on <host>" with a link back to the list.

### What's Staying the Same

- The session view and tab strip of a listed session; the `/sessions/new` pane (n7 changes it).

## Impact Analysis

### Technical Impact

`tddy-client-web` (`appRoutes.ts`), `tddy-session-web` (detail pane routing, `SessionStartView`,
`startProgressFromLog`, row click), reuse of `tddy-workspace-web` (`useTaskLog`, `TaskLogLines`) and
`tddy-session-create-web` exports (`CreateSessionStartProgress`, `StartPassphrasePrompt`; the
`startProgress` reducer types are exported for the fold).

### User Impact

A start is something you can open and watch, from any browser, on any host, until its agent is
ready.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-progress-tab.md`.

## Acceptance Criteria

- [ ] Clicking a start row opens its view with the Progress tab active and the Agent tab disabled.
- [ ] The step list and the log lines follow the start's log as it grows (clone %, each remote call).
- [ ] Cancel cancels the start on its host; the tab then shows "Cancelled" and Dismiss.
- [ ] A failed start keeps the tab open with the error; Dismiss removes it and returns to the list.
- [ ] When the start succeeds, the view switches to the session with its Agent tab active, without a
  click, and the Progress tab is gone.
- [ ] A start held by a peer is read, cancelled and dismissed on that peer.
- [ ] While the start waits on the SSH key, the passphrase prompt is shown in the tab.

## References

- Streak `#start-tab`: n1 (tags), n4 (rows, optimistic starts); n6/n7 navigate here on hand-off.
