# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

The group-session tool family's pure halves and the spawn op (see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)):

- `work_group_session_tools.rs` implemented: `groups_led_by` (the groups whose recorded session the
  caller is, in queue order), `work_group_session_tools_offered_to` (all of the family's defs when
  it leads one, none otherwise), `member_worktree_branch` — the access rule: that group's recorded
  session alone; a non-member, a merged (or closed) member and a branchless member refused, each
  as its own `MemberWorktreeRefusal`; and `disk_allows_a_worktree` (free under the floor names
  both, in GiB).
- `work_group_tools.rs`: `work_group_op_of` gained the `WORK_GROUP_SPAWN_SESSION` arm — `group_id`
  required, `session_type`/`model`/`prompt` optional.
- `work_queue_tools/args.rs`: `StackToolArgs` gained `session_type`, `model`, `prompt`.

The family stays out of `is_stack_tool`/`WORK_GROUP_TOOL_NAMES`/`read_only` on purpose: queue
access never offers it, and it writes the host's git dir.

Acceptance: `tests/work_group_session_access.rs` (5); the catalogue, vocabulary and read-only
listing tests updated by the red phase all pass with the spawn tool in its owner-only family.
