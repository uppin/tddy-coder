# 2026-12-06 — The Hosts roster section, and the work item's disk cell leaves the queue

**Type:** Feature

`HostsRosterSection` (`hosts-roster`) — the section the Work Queue pane opens with: one
`HostsRosterRow` per roster host — label, kind, origin, state chip, the scheduled shutdown with
**Extend** +1 h / +4 h and **Cancel** where advertised, **Start** / **Stop** where advertised and
applicable to the state, free disk (low marked with `data-low`; a reading older than 30 min is
worded with its age) and **Remove**, and a running start/stop's output rendered through the
pane-provided `renderTaskOutput`; `AddRosterHostPicker` offers the candidates not already on the
roster. `hostsRosterView.ts` maps `HostService.WatchHostRoster`'s `RosterHost`s to the row views
(`rosterRowViewOf`); the section is pure — props in, callbacks out.

`workItemWorktreeDisk.tsx` is removed with the cell it rendered in `WorkItemRow` and the
`WorkItemWorktreeDiskContext` provider in `WorkQueueView` — a host's free disk lives on its
roster row. The shared `LOW_FREE_SPACE_BYTES` in `tddy-workspace-web` stays (the Worktrees UI
still uses it).

Feature: [docs/ft/web/session-drawer.md § Work queue sidebar](../../../docs/ft/web/session-drawer.md#work-queue-sidebar).
