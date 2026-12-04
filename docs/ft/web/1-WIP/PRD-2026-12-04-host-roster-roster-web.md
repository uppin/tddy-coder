# The Work Queue pane opens with the session's hosts roster - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 10/10 (`feature/host-roster/roster-web`)

## Affected Features

- [docs/ft/web/hosts-screen.md](../hosts-screen.md) — host kinds and ids shown the same way
- Work Queue pane (`SessionWorkQueueTab`) — a new top section; work items lose their disk cell

## Summary

The top of the Work Queue pane is a **Hosts** section listing the session's roster, one row per host:

- label, kind (daemon / SSH / Coder / VM), origin (auto with the sessions it came from, or manual);
- state: running / stopped / starting / stopping / failed / unreachable (with the reason);
- scheduled shutdown ("stops at 18:30 · in 2 h") with **Extend** (+1 h, +4 h) and **Cancel** when
  advertised;
- **Start** / **Stop** when advertised (hidden otherwise, never a dead button);
- free disk (free / total, low marked, measured-at age);
- a running start/stop shows its **live output** (n2's `TaskLogView`) inline, collapsible;
- **Add host** (picker over known daemon hosts and derived hosts) and **Remove** per row.

Work item rows no longer show the worktree disk cell (#1088): host free disk lives here.

## Background

Operators asked to see where their work runs and to keep Coder workspaces alive / shut them down from
the queue. Storybook-first per the house pattern (#1099).

## Proposed Changes

### What's Changing

- `tddy-workqueue-web`: `HostsRosterSection` (+ row, add-host picker), pure, with exported view types;
  removal of `WorkItemWorktreeDisk` / `useWorkQueueWorktreeDisk` and their spec.
- `tddy-session-web`: `useHostRoster` (`WatchHostRoster` + actions), mounted at the top of
  `SessionWorkQueueTab`.
- Stories in `tddy-storybook/src/tddy-workqueue-web/`; Cypress pure + pane-level specs with
  `mountWithRpc` and an in-memory backend.

### What's Staying the Same

The Hosts screen, the VMs page, the rest of the pane.

## Impact Analysis

### Technical Impact

`tddy-workqueue-web`, `tddy-session-web`, `tddy-storybook`; consumes n3/n4/n7 RPCs and n2's view.

### User Impact

The roster is visible and actionable where the work is managed.

## Implementation Plan

One PR, stories first.

## Acceptance Criteria

- [ ] The pane shows the roster above pending waits, automations and the work items.
- [ ] A Coder host row shows its deadline with Extend and Cancel; Extend +1 h calls the RPC and shows
      the answered deadline.
- [ ] Start/Stop appear only when advertised; pressing Start shows the task's live output inline.
- [ ] An unreachable host shows the reason; low disk is marked.
- [ ] Add host lists known and derived hosts not yet on the roster; Remove removes the row.
- [ ] Work item rows show no disk cell.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md` (changeset)
