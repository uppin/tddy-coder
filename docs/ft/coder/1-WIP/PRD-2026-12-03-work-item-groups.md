# Work item groups: one item over gh stacks and free PRs - PRD

**Date**: 2026-12-03
**Type**: Feature
**Streak**: `#pr-groups` 1/5 (work-queue item n35)

## Affected Features

- [pr-stacking.md](../pr-stacking.md) — the work queue: its items, `needs`, waves, schedules, land,
  `work_queue_status` and the PR-management tools.

## Summary

A work item can be a **group**. A group holds one or more GitHub stacks, ordered and linear, plus
any number of free (unstacked) PRs. Each member PR is an ordinary work item that records which group
it belongs to. The group's status **rolls up** from its members. New `work_group_*` tools create a
group, add, remove and move members, and read the roll-up next to every member's own status.

## Background

A work item references at most one PR (`WorkItem.pr`). Multi-PR efforts are tracked as one item
anyway. For example, `#automations` was queued as item n33 while its work lived in #1096–#1099. The
queue then reads CI for nothing. `item_check_summaries` and `work_queue_status_view` pick one head per
item: the assigned PR, else the item's branch, else nothing. So such an item shows no PR and no checks.
The operator also cannot see from the queue that n33 is four PRs, which are merged, and which one is
red.

## Proposed Changes

### What's Changing

1. **Group items.** An item may carry a `group`: an ordered list of **stacks** (each stack is its
   member item ids bottom first, plus the GitHub stack number when the stack is registered) followed
   by **free** member ids. A member item carries `member_of: <group item id>`. An item belongs to at
   most one group. A group is never a member, and a group has no PR or branch of its own.
2. **Adding members by PR or by stack.** A member is an existing item, a PR number or a whole GitHub
   stack:
   - A **PR number** reuses the item that already holds that PR, or the item whose branch is the
     PR's head. Otherwise it adopts the PR as a new item, as `work_item_adopt` does.
   - A **stack number** reads the registered stack from GitHub (`GET repos/{o}/{r}/stacks/{n}`) and
     adds its PRs bottom first as one new stack of the group.
3. **Turning an existing item into a group.** `work_group_create` can take an existing PR-less item
   (such as n33) and make it the group. The item keeps its title, description, sessions, labels,
   badges and files.
4. **Roll-up status.** A group's status is derived from its members, never stored:
   - The **phase**:
     - `merged` only when every member is merged.
     - `open` while any member is open.
     - `planned` when none is open and some are planned.
     - `closed` when the rest are closed.
     - `empty` when the group has no members.
   - **Counts**: members, merged, open, planned, closed.
   - **Checks**, summed over the members' heads: running, failed, succeeded.
   - **Attention**: each member that needs action, with the reason. A member needs action when its
     derived status is `has-conflicts`, `needs-repoint` or `blocked`, or when its checks failed.

   The status stream, the `work_queue_status` tool and the new `work_group_status` tool all carry the
   roll-up. Each member keeps its own full status row: PR, checks, wave, chain health.
5. **Members are the units for dependencies, waves and schedules.**
   - `needs`, waves, readiness, schedules and land act on member items.
   - A group has no needs of its own. Setting dependencies on a group is refused, and so is naming a
     group as a need.
   - A group's **wave** is the highest wave among its members (0 when it has none).
   - **Arming a merge** on a group arms a merge on each open member in stack order. A propagation
     armed on a group is refused, naming the members to arm instead.
   - **Land** skips group items, because they carry no PR.
6. **Deleting.** Deleting a group detaches its members, which stay in the queue as plain items.
   Deleting a member removes it from its group.
7. **Tools** (owner-only writes; `work_group_status` is also a read for an addressed session):
   - `work_group_create { title, description?, item_id?, stack_numbers?, pull_numbers? }` creates a
     group. `item_id` names an existing PR-less item to turn into the group; `stack_numbers` adds one
     group stack per GitHub stack; `pull_numbers` adds free members.
   - `work_group_add_member { group_id, item_id | pull_number | stack_number, into?, position? }`
     adds a member. `into` is `free` (the default) or a stack's 0-based index.
   - `work_group_remove_member { group_id, item_id }` detaches a member; the item stays in the queue.
   - `work_group_move_member { group_id, item_id, into, position }` reorders a member within its
     stack or the free list, or moves it between them.
   - `work_group_status { group_id }` returns the roll-up plus each member's status, in group order
     (each stack bottom first, then the free members).

### What's Staying the Same

- A plain item (no `group`, no `member_of`) reads, writes and renders exactly as today.
- `parents` keeps its git meaning: where a member's branch is cut and rebased. Grouping changes no
  member's parents, and no branch or PR on GitHub.
- The queue's JSON wire shape only gains two optional fields. An old reader ignores them.
- Nothing is written to GitHub. Reading a stack is a read.

## Impact Analysis

### Technical Impact

- `tddy-changeset`: `WorkItem.group`, `WorkItem.member_of`, `WorkItemGroup`, `GroupStack`.
- `tddy-work-queue`: group ops, roll-up, wave/schedule/land/delete/dependency rules for groups, and
  group roll-up in the inbox status reads.
- `tddy-github`: a stack read (`GithubStackApi`) over REST.
- `tddy-service` proto: `WorkItemStatus.group` (`GroupRollupView`).
- `tddy-tool-engine` + `tddy-daemon-rpc`: the five tools.
- The orchestrator prompt (`tddy-agent-launch`) names the tools.

### User Impact

- An orchestrator tracks a stacked effort as one item and sees its CI, merged count and trouble in
  one read.
- The web view is unchanged in this PR. Member items render as ordinary rows until `#pr-groups` 2/5
  collapses them under their group.

## Implementation Plan

One PR (`#pr-groups` 1/5), the root of stack `group-model`: model, ops, roll-up, GitHub stack read,
proto field, tools, daemon handlers, feature-doc section.

## Acceptance Criteria

- [ ] A group created from a registered GitHub stack holds that stack's PRs as member items, bottom
      first, reusing items that already hold those PRs.
- [ ] An existing PR-less item can be turned into a group and keeps its title, sessions and files.
- [ ] A group's roll-up reads `merged` only when every member is merged, and lists every member with
      conflicts, a needed repoint, a block or failing checks.
- [ ] `work_queue_status` and the status stream carry the roll-up for each group, with checks summed
      over the members. A multi-PR effort tracked as one group shows its CI.
- [ ] Dependencies on a group are refused; a group's wave is the highest of its members' waves.
- [ ] Arming a merge on a group arms each open member in stack order.
- [ ] Removing or deleting a member detaches it without deleting other items. Deleting a group
      detaches its members.
- [ ] An item can be a member of only one group; a group cannot be a member.

## References

### Affected Features (Complete List)

- [pr-stacking.md](../pr-stacking.md)

### Related Documentation

- Changeset: `docs/dev/1-WIP/2026-12-03-work-item-groups-core.md` (this PR)
- Later nodes: `#pr-groups` 2/5 (web group rows), 4/5 (stack follow), 5/5 (group session)
