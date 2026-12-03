# 2026-12-03 — Work item groups on the wire: `WorkItemStatus.group`

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`proto/work_queue.proto` gains the group roll-up:

- `WorkItemStatus.group = 12` — set only on a group item, its status rolled up from its members,
  each of which keeps its own `WorkItemStatus`.
- `GroupRollupView { phase, member_count, merged, open, planned, closed, checks_running,
  checks_failed, checks_succeeded, repeated GroupAttentionView attention }` — phase is `empty`,
  `planned`, `open`, `merged` (every member merged) or `closed`; the check runs are summed over the
  members' heads.
- `GroupAttentionView { item_id, reason }` — reason is `conflicts`, `needs-repoint`, `blocked` or
  `checks-failed`.

`tddy-client-web`'s generated `work_queue_pb.ts` carries the generated types with it.
