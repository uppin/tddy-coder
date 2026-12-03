# 2026-12-03 — Work item groups: the group model on the work queue record

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`changeset/work_queue.rs` carries the group model every later `#pr-groups` node compiles against:

- `WorkItem.group: Option<WorkItemGroup>` — the item is a **group**, holding its member items in
  reading order; a group owns no PR and no branch of its own.
- `WorkItem.member_of: Option<String>` — the group item this item is a member of; an item is a
  member of at most one group, and a group is never a member.
- `WorkItemGroup { stacks: Vec<GroupStack>, free: Vec<String> }` — the stacks in order, then the
  free (unstacked) members.
- `GroupStack { number: Option<u64>, members: Vec<String> }` — one linear stack, members bottom
  first, with GitHub's registered stack number when it has one.
- `WorkItem::is_group()` and `WorkQueue::group_of(item_id)` — the two reads every consumer uses.

All four fields and types are serde-optional (`#[serde(default, skip_serializing_if …)]`), so a
queue written before groups reads unchanged and a grouped queue round-trips.
