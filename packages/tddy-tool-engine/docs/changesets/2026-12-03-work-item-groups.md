# 2026-12-03 — The five `work_group_*` tools

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`work_group_tools.rs` defines the group tools and parses their arguments:

- `work_group_create`, `work_group_add_member`, `work_group_remove_member`,
  `work_group_move_member`, `work_group_status` — advertised in that order
  (`WORK_GROUP_TOOL_NAMES`); owner tools all, with `work_group_status` also a read for an addressed
  session (`is_work_group_read_tool`), wired into the read-only allow-list and the offering rules.
- `WorkGroupOp` — the parsed operation each daemon arm runs: `Create { title, description, item_id,
  stack_numbers, pull_numbers }`, `AddMember { group_id, member, into, position }`,
  `RemoveMember`, `MoveMember`, `Status`.
- `work_group_op_of` checks the arguments: `work_group_add_member` takes **exactly one** of
  `item_id`, `pull_number` and `stack_number` (`MemberSource::{Item, Pull, Stack}`); `into` is
  `"free"` (the default), `"new_stack"` or a stack index (`GroupSlot::{Free, Stack, NewStack}`) —
  anything else is refused naming `into`; `work_group_create` needs a `title` unless it turns an
  existing item into the group.
- The tool schemas: `group_id` required on every tool but create; `into`/`position` optional on
  add and move; the tests pin the required sets and the one-read rule.
