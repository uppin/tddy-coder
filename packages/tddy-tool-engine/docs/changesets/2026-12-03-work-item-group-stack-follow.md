# 2026-12-03 — Work item group stack follow

**Type:** Feature
**PR:** [#1110](https://github.com/uppin/tddy-coder/pull/1110) (`#pr-groups` 4/5)

`WorkGroupOp::SyncStack { group_id }` and the `work_group_sync_stack { group_id }` tool
(owner-only), added to the group tools' vocabulary, catalogue, read-only table and exec-tool
admission (see
[the cross-package entry](../../../../../docs/dev/changesets/2026-12-03-work-item-group-stack-follow.md)):
it re-reads the group's registered stacks now and applies what changed upstream, as the stack
follower does on its own, and answers the applied changes.

Acceptance: `tests/work_queue_tools_catalogue.rs`, `tests/work_queue_vocabulary.rs`.
