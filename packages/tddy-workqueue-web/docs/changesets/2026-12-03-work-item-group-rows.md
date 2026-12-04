# 2026-12-03 — Work item group rows

**Type:** Feature
**PR:** [#1108](https://github.com/uppin/tddy-coder/pull/1108) (`#pr-groups` 2/5)

The queue view shows a group item as one collapsed row with its roll-up and expands it into its
member PRs (see [the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-rows.md)):

- `parseWorkQueue` reads `group` and `member_of` off the wire node, normalising a stack's absent
  number to `null`; both fields are always written (`null` when absent), so a pre-group fixture
  parses unchanged.
- `groupedRows(ordered)` folds the reading order into top-level rows (plain items and groups, never
  a listed member) and, per group, its `GroupSection`s — a stack section per declared stack with its
  members bottom first, then the free members, empty sections skipped. A member whose group is
  missing, or that the present group no longer lists, stays a top-level row.
- `groupRollupView(view)` maps the status stream's `GroupRollupView` into the row's
  `GroupRollupViewModel` (phase, counts, summed checks, the attention list in member order).
- `useGroupExpansion(queueId)` keeps the expanded group ids per queue under
  `groupExpansionStorageKey`, every `localStorage` access wrapped so a blocked store only forgets.
- `WorkItemGroupRow` renders the row: title, labels and badges, phase (`data-phase`), `merged/total`,
  summed checks, attention marker, and — expanded — the sections with each member rendered by the
  list's `renderMember`.
- `WorkItemList` folds its rows through `groupedRows`: drag, reorder and connectors work on the top
  rows, a group moves as one, and a member row is the same full row the top level renders minus the
  movement controls — the group owns its members' order.
- `useWorkItemLinksState` fills `WorkItemLinks.rollupByItemId` from the status stream; `WorkQueueView`
  builds the branch queries over every node except the members of a collapsed group.

Acceptance: `src/groupedRows.test.ts` (4), `src/groupRollup.test.ts` (2),
`src/workQueueGroups.test.ts` (1), and `cypress/component/WorkItemGroupRowsAcceptance.cy.tsx` (5).
