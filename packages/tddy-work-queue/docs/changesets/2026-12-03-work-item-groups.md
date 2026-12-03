# 2026-12-03 — Work item groups: membership ops, roll-up and the group rules

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

A work item can be a group: ordered GitHub stacks (members bottom first) plus free members, each
member an ordinary item recording `member_of` (see [tddy-changeset](../../tddy-changeset/docs/changesets/2026-12-03-work-item-groups.md)
for the model).

**Membership ops** (`item_ops/groups.rs`), pure over a `WorkQueue` and kept invariant by every op —
an item is a member of at most one group, a group is never a member and owns no PR or branch, a
member id appears once across the group:

- `create_group` (a new empty group item, numbered in reading order), `make_group` (turns an
  existing PR-less item into the group, keeping its title, sessions, labels, badges and files;
  refused for an item that holds a PR, records a branch, is already a group or is a member);
- `add_member` / `remove_member` / `move_member` over `MemberPlacement::{Free, Stack, NewStack}`,
  with the refusals in `GroupError` (`AlreadyAMember`, `GroupCannotBeAMember`, `NotAGroup`,
  `NoSuchStack`, `CannotBecomeAGroup`, …);
- `members_in_order` — each stack bottom first, in stack order, then the free members;
- `member_for_pull` — reuse-or-adopt lookup: the item holding the PR by its assigned number, else
  the item whose branch is the PR's head; groups never match;
- `forget_item` — what `delete_work_item` calls before it removes the node: a deleted group detaches
  all its members, a deleted member leaves its group.

**Roll-up** (`group_rollup.rs`), derived on every read, never stored: `rollup(&[MemberFacts]) ->
GroupRollup` gives the phase (`merged` only when every member is merged, `open` while any member is
open, `planned` when none is open and some are planned, `closed` for the rest, `empty` with no
members), the member counts, the checks summed over the members' heads, and one `MemberAttention`
per member and reason (`conflicts`, `needs-repoint`, `blocked`, `checks-failed` — in member then
reason order). `member_facts` reads a member's phase from the live PR state, else the recorded
`pr_status`, else planned; `rollup_view` puts it on the wire as `GroupRollupView`.

**Group rules in the existing engines:**

- `lineage::set_dependencies` refuses a group as the item or among its needs (`LineageError::Group`)
  — the members are the units.
- `waves::wave_items` derives the waves over the items with groups left out; `waves::group_waves`
  reports each group's wave as the highest wave among its members, 0 for a group with none. The
  daemon's wave readers and `inbox_reads::work_queue_status_view` derive over `wave_items`.
- `schedule::arm` refuses a group (`ScheduleError::Group`, naming its members); `arm_group` arms a
  merge on each open member in group order and refuses a propagation the same way.
- Land needs no change: it walks the waves, and groups are out of them.

**Status reads** (`inbox_reads::work_queue_status_view`): each group item's `WorkItemStatus.group`
carries the roll-up folded from its members' own statuses, read in the same view through the inbox
— so the status stream and `work_queue_status` show a multi-PR effort's CI without a second read. A
group whose record names a member the queue no longer holds reads no roll-up, the way a cycle reads
wave 0.

Acceptance: `tests/work_item_groups_unit.rs` (18 tests), `tests/group_rollup_unit.rs`,
`tests/group_rules_unit.rs`, `tests/group_rollup_through_inbox_acceptance.rs` (over the scripted
fake `ConditionalRead`), and `src/item_ops/nodes/tests/delete.rs`'s group delete case.
