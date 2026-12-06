# 2026-12-06 — The Work Queue pane opens with the session's hosts roster

**Type:** Feature

`#host-roster` 10/10 ([#1129](https://github.com/uppin/tddy-coder/pull/1129)) — web half of the
hosts roster, on top of the RPCs nodes 3, 4 and 7 delivered and node 2's task-output view.

- **tddy-workqueue-web**: `HostsRosterSection` (`hosts-roster`) with `HostsRosterRow` and
  `AddRosterHostPicker`, pure — props in, callbacks out; `hostsRosterView.ts` maps
  `HostService.WatchHostRoster`'s `RosterHost`s to `RosterHostRowView` / `AddableHostView`
  (`rosterRowViewOf`); `EXTEND_STEP_MS` (1 h). The section is mounted first in
  `SessionWorkQueueTab`, above pending waits, automations and the work items, with
  `renderTaskOutput` answered by `TaskLogView`. `workItemWorktreeDisk.tsx`
  (`useWorkQueueWorktreeDisk`, `WorkItemWorktreeDisk`, the `WorkItemWorktreeDiskContext`
  provider in `WorkQueueView`, the cell in `WorkItemRow`) and its spec are removed — the shared
  `LOW_FREE_SPACE_BYTES` in `tddy-workspace-web` stays.
- **tddy-session-web**: `useHostRoster(sessionId, daemonInstanceId)` — watches the roster on the
  daemon that holds the session (`daemonInstanceId`, else the selected daemon), keeps only what
  the stream delivered (each event carries the whole roster), drops events from an abandoned
  stream (the LiveKit transport keeps one delivering; the generation guard is the pattern
  [2026-09-15-rpcservice-has-no-cancellation-surface](../../todo/2026-09-15-rpcservice-has-no-cancellation-surface.md)
  describes), computes the add picker's candidates from `ListKnownHosts` / `ListDerivedHosts`
  minus the roster, and exposes the five actions; a failed action or watch is reported, not held.
- **tddy-storybook**: seven `HostsRosterSection` stories (Coder running with deadline, starting
  with live output, SSH with no actions, unreachable, low disk, empty roster, add picker open).

Tests: `HostsRosterSectionAcceptance.cy.tsx` (6 pure specs, props in / callbacks out) and
`SessionWorkQueueHostsRosterAcceptance.cy.tsx` (4 pane specs over `mountWithRpc` +
`aSessionsDrawerBackend` answering the roster, lifecycle and task RPCs in memory).
