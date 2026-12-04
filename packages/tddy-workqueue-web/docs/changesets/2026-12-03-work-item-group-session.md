# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

Starting a group's one session from the queue view (see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)):

- `groupSessionStart.ts` implemented: `startGroupSessionBlocker` — a live group session (the
  group's `sessionId` in the live set, the `isActive` liveness the session list carries) names it;
  nothing left to work on (every member in group order merged/closed or branchless) says so;
  otherwise `null`. `groupSessionInitialValues` — the first workable member's branch,
  `work_on_selected_branch`, the group item as the session's work item, the queue parent, and the
  group's title and description as the first prompt.
- `WorkItemGroupRow.tsx` renders its new props: the **Start group session** button
  (`work-item-group-start-session-<id>`, disabled with the blocker as its title) and the live
  group session's chip (`work-item-group-session-<id>`, the caller-supplied indicator inside,
  clicking opens the session).
- `WorkItemList.tsx` passes the control, the per-group blocker and the chip (the group's recorded
  session joined against the session list's `isActive`) through; `WorkQueueView.tsx` routes a
  group's start to the same start-session dialog with `groupSessionInitialValues`, and computes
  the blockers.

Acceptance: `src/groupSessionStart.test.ts` (4),
`cypress/component/WorkItemGroupSessionAcceptance.cy.tsx` (3).
