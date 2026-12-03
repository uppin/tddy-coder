# Work queue view: a group is one row that expands into its member PRs - PRD

**Date**: 2026-12-03
**Type**: Feature (web)
**Streak**: `#pr-groups` 2/5 (stack `group-model`, on top of 1/5)

## Affected Features

- [pr-stacking.md](../pr-stacking.md) § Web UI (the work-queue view's rows, live status, row actions).

## Summary

The work-queue view shows a group item as **one collapsed row**. The row shows the group's roll-up
status, its member count and its summed checks. Expanding it shows each member PR as its own row,
nested under the group. The rows come in group order: each stack bottom first, then the free PRs.
Each member row keeps that PR's live status and every action a plain row has. The screens are built
and reviewed in Storybook first, then wired to the real queue and status stream.

## Background

After `#pr-groups` 1/5, a group and its members are queue data, and the status stream carries a
roll-up. Without this node the view shows every member as a top-level row and the group as a row
with no PR. That is noisier than before the groups existed.

## Proposed Changes

### What's Changing

1. **Top-level rows.** Member items are no longer top-level rows. Each group takes the place in the
   reading order its own `display_order` gives it.
2. **Collapsed group row.** It shows:
   - the title;
   - the roll-up phase badge (`merged` / `open` / `planned` / `closed` / `empty`);
   - `merged/total` members;
   - the summed checks (running / failed / succeeded), shown as on a PR row;
   - an attention marker, when any member needs action, naming how many and why;
   - the group's labels and badges, as on any row.

   Collapsed is the default.
3. **Expanded group row.**
   - Each stack is a sub-header: "stack #N", or "stack" when it is unregistered. Its members follow,
     bottom first. Then a "free PRs" sub-header and the free members.
   - Each member row is the existing `WorkItemRow` with its existing status, checks, chain health,
     controls and session indicators.
   - Live branch reads (`QueryBranch`) run only for the members of an expanded group, so a collapsed
     group adds no polling.
4. **Expansion is a per-viewer convenience.** It is remembered in browser storage per queue and per
   group, and the view works without it.
5. **Storybook first.** Before any wiring, stories show:
   - a collapsed group;
   - an expanded group with one stack;
   - two stacks plus free PRs;
   - a mixed-status roll-up with attention;
   - an all-merged group;
   - an empty group;
   - a group with failing checks.

### What's Staying the Same

- Plain items render exactly as today.
- No new RPC. The view reads the queue JSON and the status stream it already subscribes to.
- Member rows keep every action, unchanged.
- Group membership is not edited from the web in this node. The `work_group_*` tools do that.

## Impact Analysis

### Technical Impact

- `tddy-workqueue-web`: `parseWorkQueue` reads `group` / `member_of`; the list's ordering and
  grouping; a `WorkItemGroupRow` component; the roll-up view model from `WorkItemStatus.group`.
- `tddy-storybook`: group stories.

### User Impact

One row per multi-PR effort, expandable to the PRs. The operator sees at a glance which effort is
red, conflicting or done.

## Implementation Plan

One PR (`#pr-groups` 2/5), based on 1/5's branch. Stories first, then the list wiring and the
Cypress acceptance spec.

## Acceptance Criteria

- [ ] A queue with a group shows the group as one collapsed row with its phase, `merged/total` and
      summed checks, and shows none of its members as top-level rows.
- [ ] Expanding the group shows its members nested in group order: stack sub-headers, members bottom
      first, then the free PRs. Each member is a full row with its own status and actions.
- [ ] A group with any member in conflict, needing a repoint, blocked or with failing checks shows the
      attention marker with the count.
- [ ] A collapsed group issues no branch queries for its members.
- [ ] The expansion state survives a reload in the same browser, and the view renders when storage is
      unavailable.
- [ ] Storybook stories exist for every listed state.

## References

### Affected Features (Complete List)

- [pr-stacking.md](../pr-stacking.md)

### Related Documentation

- Changeset: `docs/dev/1-WIP/2026-12-03-work-item-group-rows.md`
- Depends on `#pr-groups` 1/5 (group model + roll-up).
- Backlog: [`2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md`](../../../dev/todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md) (the expanded-only rule keeps this node from adding to it)
