# A group follows its gh stack: upstream changes are applied and announced - PRD

**Date**: 2026-12-03
**Type**: Feature
**Streak**: `#pr-groups` 4/5 (stack `group-model`)

## Affected Features

- [pr-stacking.md](../pr-stacking.md): work item groups, the GitHub inbox, and work-queue activity.

## Summary

When a group holds a **registered** GitHub stack, the daemon's GitHub inbox watches that stack. When
GitHub's membership of the stack changes, the daemon **applies the change to the group** on its own:

- a PR added upstream is adopted as a member at its stack position;
- a removed PR is detached and stays in the queue as a plain item;
- the member order follows GitHub's order.

The daemon then **emits a work-queue activity event** that the queue owner sees and can watch. The
group also carries a badge naming the last change applied.

## Background

Stacks change after they are grouped: `/add-to-pr-stack`, a reorder with unstack and re-link, or a
merged root. The operator chose detection by the inbox with automatic application over a manual sync.
The GitHub stack API (`repos/{o}/{r}/stacks/{n}`) is readable; GitHub's events feed carries no stack
event, so the inbox has to poll the stack row itself.

## Proposed Changes

### What's Changing

1. **Inbox stack rows.** The inbox gains a stack row, read with an ETag like its other rows. A
   watched stack is revalidated on its own cadence (once a minute, paused when quota is low). A change
   to it is announced to subscribers as a stack event.
2. **Follower.**
   - The daemon keeps one follower per queue that has a group with a registered stack. It starts when
     such a group is created or reattached at daemon start, and stops when none is left.
   - On each stack event, and once when it starts, the follower compares GitHub's member PRs with the
     group stack's members and applies the difference. It reuses the `#pr-groups` 1/5 member ops:
     - **Added PR**: reuse the item that holds it, or adopt it. Place it at GitHub's position.
     - **Removed PR**: detach the member. The item stays in the queue.
     - **Order**: the members follow GitHub's order.
     - **Stack gone** (unstacked, 404): the group stack keeps its members and forgets the number.
       The event says the stack is no longer registered.
3. **Event.** A `group stack changed` work-queue activity carries:
   - the group id, the stack number;
   - the PRs added, the PRs removed;
   - whether the order changed or the stack is gone.

   It is published like the other queue activities (reorders, lands, fired schedules), so an
   orchestrator watching its queue sees it. Like PR events, it wakes no one by default.
4. **Badge.** The group carries a `stack-sync` badge with the last applied change, for example
   "stack #1105: +#1110 −#1103". The web already renders badges.
5. **Tool.** `work_group_sync_stack { group_id }` makes the follower re-read the group's stacks now
   and apply what changed. It returns the same change report.

### What's Staying the Same

- Nothing is written to GitHub. The follower reads stacks and writes the queue only.
- A group stack without a number (unregistered) is never followed.
- Members' own items, PRs, sessions and parents are not touched beyond membership and order.

## Impact Analysis

### Technical Impact

- `tddy-github-inbox`: stack row, stack event kind, stack poll cadence.
- `tddy-github`: stack response parsing shared with 1/5's stack read.
- `tddy-daemon-rpc`: the follower beside `schedule_watch`, the sync tool, activity publish.
- `tddy-session-activity`: `WorkQueueChange::GroupStackChanged`.
- `tddy-session-lifecycle`: the exhaustive inbox row match in `svc_pr_watch_wiring.rs`.
- `tddy-tool-engine`: the sync tool.

### User Impact

A group stays in step with its stack without anyone re-adding PRs. The orchestrator is told when the
stack changed under it.

## Implementation Plan

One PR (`#pr-groups` 4/5), based on 2/5's branch for linearity. It needs only 1/5's behaviour.

## Acceptance Criteria

- [ ] A PR added to a followed stack on GitHub becomes a member of the group at its stack position
      without a tool call, and an existing item holding that PR is reused.
- [ ] A PR removed from the stack is detached and stays in the queue.
- [ ] A reordered stack reorders the group's members.
- [ ] An unstacked stack keeps its members, loses its number, and the event says so.
- [ ] Each applied change publishes one `group stack changed` activity to the queue owner and sets
      the group's `stack-sync` badge. An unchanged stack publishes nothing.
- [ ] `work_group_sync_stack` applies a pending change immediately and returns the report.
- [ ] A stack row is revalidated on its own cadence with an ETag, and an unchanged stack (`304`)
      costs no event.

## References

### Affected Features (Complete List)

- [pr-stacking.md](../pr-stacking.md)

### Related Documentation

- Changeset: `docs/dev/1-WIP/2026-12-03-work-item-group-stack-follow.md`
- Depends on `#pr-groups` 1/5.
- Backlog: [`2026-11-21-trunk-watch-reads-github-com-only.md`](../../../dev/todo/2026-11-21-trunk-watch-reads-github-com-only.md) and
  [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../../../dev/todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md)
  apply to stack rows as to every inbox row (reference).
