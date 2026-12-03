# A group owns one session over all its PRs, with a worktree per member on demand - PRD

**Date**: 2026-12-03
**Type**: Feature
**Streak**: `#pr-groups` 5/5 (stack `group-model`, top)

## Affected Features

- [pr-stacking.md](../pr-stacking.md): work item groups, `work_item_spawn_session`, linked sessions,
  and work-queue access.

## Summary

A group can have **one session whose scope is all of its PRs**: a sweep, a cascade rebase, or a fixer
working across the stack.

- The session is linked to the **group**, not to a member. Members keep their own per-PR sessions.
- The session starts on the group's first unmerged member's branch.
- It asks for a worktree for any other member **on demand**, with one tool call per member.
- The orchestrator starts it with a tool. The operator starts it from the group row.

## Background

Today a session is tied to one item, one branch and one worktree. Cross-PR work such as
`/pr-stack-rebase` cascades, stack sweeps and the yolo serial fixer runs either in the orchestrator's
own checkout or in a hand-made worktree that the queue knows nothing about. The operator asked for a
worktree per member, created on demand: `target/` costs 20–46 GiB per tree here, so creating every
worktree up front is wasteful.

## Proposed Changes

### What's Changing

1. **`work_group_spawn_session { group_id, session_type?, model?, prompt? }`** (queue owner only).
   - It starts the group's session through the daemon's start path, on the branch of the group's
     **first unmerged member** (`work_on_selected_branch`). That member's existing worktree is reused
     when it has one.
   - `session_type` and `model` default to the caller's own, as `work_item_spawn_session` does (see
     AGENTS.md "Agents and models"; the pairing is never crossed).
   - The brief carries:
     - the group's title and description;
     - its members in group order, each with item id, PR number, branch, base and phase;
     - the tools for asking for member worktrees and reading the group;
     - the operator's `prompt`, when given.
   - The group's files are attached as start files, as an item's are.
   - It refuses:
     - a group with no unmerged member;
     - a group that already has a live session (naming it);
     - a first member whose worktree is held by a live member session (naming it).
2. **The link.** The group item records the session as its `session_id`, so the session is
   *addressed* by the queue and the web shows it on the group row. A member's own `session_id` is
   untouched.
3. **`work_group_member_worktree { group_id, item_id }`**, offered **only** to the session recorded
   on that group, and served only for that group's members:
   - It returns the path of a worktree on the member's branch: the existing one when the branch
     already has a worktree, otherwise a new one at `<repo>/.worktrees/<name>`.
   - It refuses, naming the session, when a live member session holds that worktree.
   - Before creating a worktree, it checks free disk space and refuses below the daemon's low-space
     floor (25 GiB, `LOW_FREE_SPACE_BYTES`), naming the free space and the floor.
   - Merged members are refused: there is nothing to work on.
4. **Reads for the group session.** `work_group_status` and `work_queue_status` on its queue, as an
   addressed session reads today.
5. **Web.**
   - The group row (`#pr-groups` 2/5) gains **Start group session**. It opens the start-session form
     prefilled for the group: the first unmerged member's branch, "work on selected branch", and the
     brief. It is disabled with the reason when a live group session exists or no member is unmerged.
   - When a group session exists, the row shows its session indicator and link, as a plain row shows
     its own session.
   - Storybook stories come first.

### What's Staying the Same

- Member sessions, `work_item_spawn_session` and the per-item start path are unchanged.
- The owner's tool set is unchanged apart from the new tools; an addressed member session gains
  nothing.
- No worktree is created that the session did not ask for, and none is ever deleted by these tools.

## Impact Analysis

### Technical Impact

- `tddy-tool-engine`: the two tools, and the access rule for the group-session-only tool.
- `tddy-daemon-rpc`: the spawn leg (beside `spawn_child`), the member worktree leg (with
  `tddy_git::add_worktree_for_existing_branch` / `worktree_path_for_branch` and `filesystem_space`),
  and the serve-time check.
- `tddy-agent-launch`: the group brief and start files.
- `tddy-workqueue-web` + `tddy-storybook`: the row control and the session indicator.

### User Impact

One agent can sweep, cascade or fix a whole stack as a tracked queue session, with worktrees made
only where it actually works.

## Implementation Plan

One PR (`#pr-groups` 5/5), on top of 4/5's branch. It needs 1/5's model and tools and 2/5's group row.

## Acceptance Criteria

- [ ] `work_group_spawn_session` starts a session on the first unmerged member's branch, records it as
      the group's session, and leaves the members' sessions alone.
- [ ] The session's brief lists every member in group order with PR, branch, base and phase.
- [ ] The group session can get a worktree for another member with `work_group_member_worktree`; a
      second call returns the same path; a branch that already has a worktree is reused.
- [ ] `work_group_member_worktree` is offered to the group's session only, and refused for an item
      outside the group, for a merged member, for a worktree a live member session holds, and below
      the free-space floor, each naming why.
- [ ] Spawning is refused for a group with a live session or no unmerged member.
- [ ] The group row offers Start group session, disabled with a reason when spawning would be
      refused, and shows the live group session once started.

## References

### Affected Features (Complete List)

- [pr-stacking.md](../pr-stacking.md)

### Related Documentation

- Changeset: `docs/dev/1-WIP/2026-12-03-work-item-group-session.md`
- Depends on `#pr-groups` 1/5 (model, tools) and 2/5 (group row).
- Backlog: [`2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md`](../../../dev/todo/2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md): member worktrees are made on the queue owner's host only (reference).
