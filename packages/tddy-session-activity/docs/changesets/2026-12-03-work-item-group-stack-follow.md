# 2026-12-03 — Work item group stack follow

**Type:** Feature
**PR:** [#1110](https://github.com/uppin/tddy-coder/pull/1110) (`#pr-groups` 4/5)

`WorkQueueChange::GroupStackChanged { group_id, stack_number, added, removed, reordered, gone }` —
the record a stack follower leaves behind (see
[the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-stack-follow.md)):

- Its `describe` arm reads `followed stack #N: +#X −Y [reordered] [gone]`, `unchanged` when the
  change is empty.
- `Actor::StackFollower` describes itself as `the stack follower`, and — like an event the queue's
  own agent made — never wakes the queue's owner: a followed stack's change is recorded and
  watchable, not delivered.

Acceptance: `tests/group_stack_changed_activity.rs` (2).
