# 2026-12-03 — Work item group stack follow

**Type:** Feature
**PR:** [#1110](https://github.com/uppin/tddy-coder/pull/1110) (`#pr-groups` 4/5)

New `item_ops/group_stack_sync.rs` — what differs between a group stack and GitHub's, and applying
that difference through the membership ops of `item_ops::groups` (which are not edited) (see
[the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-stack-follow.md)):

- `stack_change(queue, group_id, stack_index, github) -> StackChange` — pure. Members are matched
  to GitHub's pulls the way `member_for_pull` matches: assigned PR, else the branch being the PR's
  head. `added` carries each PR GitHub lists that no member holds, with its 0-based position;
  `removed` the members' PR numbers GitHub no longer lists; `reordered` whether the members GitHub
  still lists are in another order there; `gone` when GitHub answered the stack is gone. Refused
  for a group stack that has no number — an unregistered stack is not followed.
- `apply_stack_change(...)` applies a change: each added PR's item (resolved by the caller —
  reused, else adopted) joins at its position, each removed PR's member is detached and stays in
  the queue, the members are put in GitHub's order (a member GitHub does not name and the change
  does not remove keeps its place after them), and a gone stack forgets its number. A refusing
  apply on a candidate leaves the queue unwritten.
- `stack_sync_badge_text(change)` — the one-line badge text, e.g. `stack #1105: +#1110 −#1103`;
  `followed_stacks(queue)` — every `(group, stack index, number)` the follower watches.

Acceptance: `tests/group_stack_change_unit.rs` (7).
