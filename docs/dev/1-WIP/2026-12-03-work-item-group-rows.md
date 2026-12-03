# Changeset: Work queue view — a group is one row that expands into its member PRs

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1108](https://github.com/uppin/tddy-coder/pull/1108)
**Complexity**: 3 — two web packages (workqueue-web, storybook), Storybook-first, Cypress component acceptance, no proto change

## Initial Discovery

[2026-12-03-work-item-group-rows-initial-discovery.md](./2026-12-03-work-item-group-rows-initial-discovery.md)

## Prerequisites

### ⚠ DURING — PR-Stack `QueryBranch` call-volume follow-ups — [`2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md`](../todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md)

Member rows would add one `QueryBranch` per member per round. This node queries members only while
their group is expanded, so it adds no polling for a collapsed group. Recorded, not fixed: batching
is that entry's own work.

## Affected Packages

- **tddy-workqueue-web**: [README.md](../../../packages/tddy-workqueue-web/README.md) — `workQueue.ts` (parse `group` / `member_of`), `WorkItemList.tsx` (group-aware ordering and nesting), new `WorkItemGroupRow.tsx`, `groupRollup.ts` (view model from `WorkItemStatus.group`), `branchQueries.ts` (expanded-only member queries)
- **tddy-storybook**: `src/tddy-workqueue-web/WorkItemGroupRow.stories.tsx`

## Related Feature Documentation

- [PRD-2026-12-03-work-item-group-rows.md](../../ft/coder/1-WIP/PRD-2026-12-03-work-item-group-rows.md)

## Summary

The queue list renders each group as one collapsed row with its roll-up. Expanding the row nests the
member rows: stack sub-headers with members bottom first, then the free PRs. Each member row is a
full `WorkItemRow`. The stories are written and reviewed first, then the list is wired.

## Background

See the PRD. After n1 the queue JSON carries `group` / `member_of`, and `WorkItemStatus.group`
carries the roll-up.

## Responsibility

- Parsing: `WorkItem.group?: { stacks: { number: number | null; members: string[] }[]; free: string[] }`
  and `WorkItem.memberOf: string | null` in `parseWorkQueue`.
- Ordering: `orderWorkItems` / a new `groupedRows(nodes)` returns the top-level rows (plain items and
  groups, no members) and, per group, its members in group order with their sub-header boundaries.
- `WorkItemGroupRow` shows:
  - title, roll-up phase badge, `merged/total`, summed checks, attention count with reasons;
  - labels and badges;
  - an expand/collapse toggle that renders the nested `WorkItemRow`s.
- `groupRollupView(status)` turns the `GroupRollupView` proto into the row's view model.
- Expansion state is stored per queue and per group in `localStorage`, wrapped in try/catch, and
  defaults to collapsed.
- Member `QueryBranch`es run only for the members of an expanded group.
- Stories, written first: collapsed, expanded one stack, two stacks + free, mixed with attention,
  all merged, empty, failing checks.

## Boundaries

- No membership editing from the web (the tools own it).
- No group-session control (`#pr-groups` 5/5 adds it to this row).
- No stack-follow UI beyond the badge every row already renders (`#pr-groups` 4/5 sets the badge).
- No new RPC and no proto change.

## Placement

**Streak:** `#pr-groups` — n2 of 5
**Unit:** stack `group-model` — position 2 of 4 (n1 · **n2** · n4 · n5)
**Base:** `feature/pr-groups/group-model` (n1, #1107)
**Why stacked:** it reads n1's wire fields (`group`, `member_of`, `WorkItemStatus.group`). Its
Cypress spec feeds a status stream carrying n1's `GroupRollupView`.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` group-model (#1107) | `WorkItem.group` / `member_of` in the queue JSON; `GroupRollupView` and `WorkItemStatus.group` in `work_queue.proto` (generated `work_queue_pb`) | parses the JSON fields; renders the roll-up from the generated type | change the proto, the JSON shape or any Rust |

## Draft PR contract

The first push carries the stories (rendering from fixture data), the `WorkItemGroupRow` props
interface, `groupedRows` / `groupRollupView` signatures, and the failing Cypress spec and unit tests.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes, once n1's contract commit is pushed. Its tests feed fixture queue JSON and a
scripted status stream through `anInMemoryRpcBackend`, so they need n1's published surface (the JSON fields
and the generated `GroupRollupView` type) and none of n1's Rust behaviour. A surface dependency, not a
behaviour need.
**Concurrent with:** n1, n3.
**Blocks:** n5 (adds its control to this row).

    n1 ⇒ n2, n4, n5      n2 ⇒ n5      (n3: standalone)

## Scope

- [ ] Stories first, reviewed
- [ ] Parse + grouping
- [ ] Group row with roll-up
- [ ] Nested member rows with their actions
- [ ] Expanded-only branch queries
- [ ] Expansion persistence

## Technical Changes

### State A (Current)

`WorkItemList` renders every node as a `WorkItemRow` in `orderWorkItems` order. Rows have connector
gutters (`WorkItemConnectors`), drag handles, and an expanded-details state (`expandedNodeIds`).
Branch queries come from `plannedNameBranches` / `useQueryBranch`. The one story file is
`tddy-storybook/src/tddy-workqueue-web/WorkItemList.stories.tsx`.

### State B (Target)

Members are nested under their group row. Groups take part in drag/reorder at top level. Connectors
are drawn among top-level rows only, and within an expanded group's stack.

### Delta (What's Changing)

See Responsibility.

## Acceptance Tests

### tddy-workqueue-web

- `cypress/component/WorkItemGroupRowsAcceptance.cy.tsx`:
  - `shows a group as one collapsed row with its rollup and no member rows`
  - `expands a group into its members, stacks bottom first then free PRs`
  - `marks a group whose member needs attention with the count and reasons`
  - `issues no branch queries for the members of a collapsed group`
  - `remembers a group's expansion across a remount and renders without storage`
- `src/groupedRows.test.ts`:
  - `top-level rows hold plain items and groups but no members`
  - `a group's members come in group order with stack boundaries`
  - `a member whose group is missing is shown as a plain row`
  - `a group with no free members has no free section`
- `src/groupRollup.test.ts`:
  - `maps the phase, the counts, the summed checks and the attention list`
  - `maps every phase word`
- `src/workQueueGroups.test.ts`:
  - `reads a group's stacks and free members, and each member's group`

### tddy-storybook

- `src/tddy-workqueue-web/WorkItemGroupRow.stories.tsx`: Collapsed, ExpandedOneStack,
  TwoStacksAndFreePrs, MixedWithAttention, AllMerged, Empty, FailingChecks, RollupNotYetRead
  (render the stub until green; reviewed with the operator at the start of green)

## Testing Plan

Storybook stories (visual review) plus Cypress component tests with `mountWithRpc` +
`anInMemoryRpcBackend` (never `cy.intercept`), scoped to this spec. Unit tests run with bun test.
Full Cypress runs belong to CI (about 50 minutes).

## Technical Debt & Production Readiness

_(populated during development)_

## Red-phase notes (2026-12-03)

- Surface: `WorkItem.group?` / `memberOf?` (optional, so pre-group fixtures stay valid),
  `WorkItemGroup`, `GroupStack`; `groupedRows`, `GroupSection`, `GroupedRows`; `groupRollupView`,
  `GroupRollupViewModel`; `useGroupExpansion` + `groupExpansionStorageKey`; `WorkItemGroupRow`
  (props + test ids in its doc comment); `WorkItemLinks.rollupByItemId?`. The Cypress fixtures gained
  `group`, `memberOf` and `pr`.
- Wiring left to green: `parseWorkQueue` reading the fields, `useWorkItemLinksState` filling
  `rollupByItemId`, `WorkItemList` folding rows through `groupedRows` and rendering
  `WorkItemGroupRow`, and `WorkQueueView` passing only expanded groups' members to
  `buildBranchQueries`.

## Decisions & Trade-offs

- **Collapsed by default, remembered per viewer.** It is a per-viewer convenience, so it lives in
  browser storage, not in the queue.
- **A member without its group** (a stale `member_of`) renders as a plain row, so it never disappears.

## Refactoring Needed

### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)

## TODO

- [x] Record initial discovery (`2026-12-03-work-item-group-rows-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Stories first (reviewed)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched specs and unit tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Wrap docs (/pr-wrap)
