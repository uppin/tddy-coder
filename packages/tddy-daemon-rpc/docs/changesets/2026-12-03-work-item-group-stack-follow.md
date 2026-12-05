# 2026-12-03 — Work item group stack follow

**Type:** Feature
**PR:** [#1110](https://github.com/uppin/tddy-coder/pull/1110) (`#pr-groups` 4/5)

The stack follower — the background writer that applies a group's upstream stack changes (see
[the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-stack-follow.md)):

- New `work_queue/stack_follow.rs`, sibling of `schedule_watch.rs` and following its pattern:
  subscribed before its first pass so a change landing during it is not missed, one follower per
  queue (`ensure_follower`, keyed by store + project + queue, nudged — never duplicated — by a
  later registration), ending when no group stack has a number, and `reattach_stack_followers()`
  restoring every queue's follower at daemon start (`families.rs::start_stack_followers`, wired in
  the daemon's runtime mount).
- Each pass diffs every followed stack of a group against GitHub and applies the difference through
  `item_ops::group_stack_sync`, writes through `WorkQueueStore::update` on a candidate (a refusing
  apply leaves the queue unwritten), publishes `WorkQueueChange::GroupStackChanged` through the
  queue's notification bus as `Actor::StackFollower`, and sets the group's `stack-sync` badge. A
  stack whose read fails is logged and skipped, never treated as gone; an added PR is adopted as
  `work_item_adopt` does, with its detail read once.
- `work_group_sync_stack { group_id }` (owner-only) runs the same sync on demand through the tool
  caller's project account (`group_ops/through_tool_github.rs` — the way the group tools read, not
  through the inbox) and answers the applied changes; a sync that succeeded, and a group op that
  registered a stack, keep a follower on the queue from then on.
- `group_ops.rs` grew past the 500-production-line budget with this work (506 → 651) and was
  decomposed in this PR through `tddy-tools restructure`: the serving methods into
  `group_stack_sync.rs`, `work_group_status` into `group_status.rs`, the GitHub adapter and the
  stored-record status rows into `group_ops/through_tool_github.rs` and `group_ops/status_rows.rs`
  — `group_ops.rs` 380 lines after.

Acceptance: `tests/group_stack_follow_acceptance.rs` (2) and the follower's unit tests in
`src/work_queue/stack_follow.rs` (3) — a scripted inbox stepped with injected time over a temp
`WorkQueueStore` and a recording notification bus.
