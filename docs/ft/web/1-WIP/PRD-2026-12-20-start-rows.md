# A starting session shows in the session list at once - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n4 of 8 (branch `feature/start-tab/start-rows`)

## Affected Features

- **Primary**: [session-drawer.md](../session-drawer.md) § Drawer Items, § Project Groups, § Cross-Host
  Active Sessions (`SessionManager`) — the drawer lists starts as rows.

## Summary

The session drawer shows every start the daemon lists (`include_starts`) as a row in its project's
group, above that project's sessions: the agent label, a spinner, and the start's latest progress
line. A failed or cancelled start shows an error mark, the error, and a × that dismisses it
(`DismissSessionStart` on the host that ran it). The drawer also takes a start the browser itself
just made (`addOptimisticStart`), so the row appears before the next list event. When the start's
session is listed, the start row goes and the session row takes its place.

## Background

Today a start appears nowhere in the drawer until the session exists — minutes for a target start.
n3 makes `WatchSessions` carry starts; this node shows them.

## Proposed Changes

### What's Changing

1. `SessionManager` keeps starts beside sessions: `starts` from `snapshot.starts`, `startUpsert`,
   `startRemoved`; `addOptimisticStart(entry)` (an optimistic start is replaced by the listed one
   with the same `taskId`, and dropped once a session with its `sessionId` is listed). The watch is
   opened with `includeStarts: true`.
2. `SessionDrawer` renders a `SessionStartRow` per start in its project group (unknown project →
   "Other"), newest first, above the group's sessions, never folded under "More". The collapsed
   strip shows a spinner dot per running start.
3. Row content: label (`display_name`, else the agent and session type), the target or host badge
   when not the selected host, and:
   - running → spinner + `latest_line` (one line, ellipsized);
   - failed / cancelled → error mark + the error (or "Cancelled") + × (`sessions-start-dismiss-<taskId>`);
   - succeeded (until its session is listed) → check mark + "Ready".
4. × calls `DismissSessionStart` on the start's owning host (`daemonInstanceId`, through the host
   connector) and removes the row when the call succeeds; a refusal is shown on the row.
5. Rows are not selectable yet (n5 makes them open the start).

### What's Staying the Same

- Session rows, their indicator, partition, sort and selection.
- The create flows (they hand off in n6/n7).

## Impact Analysis

### Technical Impact

`tddy-session-web`: `sessionManager.ts`, `useSessionManager.ts`, `useSessionsDrawerSessionList.ts`,
`SessionDrawer.tsx`, a new `SessionStartRow.tsx`; Cypress specs and page objects; a Storybook story.
`SessionsDrawerScreen.tsx` (593, over budget, operator no-split) gets wiring only.

### User Impact

Starts are visible in the list from their first second, from any client that started them
(web, orchestrator, spawned conversations).

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-start-rows.md`.

## Acceptance Criteria

- [ ] A running start listed by the daemon appears in its project group with a spinner and its
  latest line, and the line updates as the daemon sends upserts.
- [ ] When the start's session is listed, the start row is replaced by the session row.
- [ ] A failed start shows its error and a ×; × dismisses it on its owning host and the row goes.
- [ ] A start added with `addOptimisticStart` shows at once and is not duplicated when listed.
- [ ] A start on another host is dismissed on that host.

## References

- Streak `#start-tab`: consumes n3's proto; n5 makes rows open the Progress tab; n6/n7 add starts
  optimistically.
