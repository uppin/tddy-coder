# 2026-12-03 — The `work_group_*` tools on the daemon

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`exec_tool/work_queue_tools/group_ops.rs` serves the five group tools:

- Membership edits run under the queue's record lock through `tddy_work_queue::item_ops::groups`.
  Each edit is applied to a candidate built from the freshly-read queue and written only when
  accepted, so a refused edit leaves the queue unchanged.
- A PR no item holds yet is **adopted** first (`adopt_pr_as_stack_node`, as the project's account)
  and recorded as the new item's assigned PR (`WorkItem.pr`, as `work_item_assign_pr` does); the
  item holding it — by assigned PR or by head branch — is reused. A **stack number** is read
  once from GitHub (`tddy_github::stacks::GithubStackApi` through the daemon's GitHub port's new
  `WorkQueueGithubClients::stacks_for`, default refusal) and its PRs are added bottom first as one
  new stack of the group.
- `work_group_status` refreshes the queue the way `work_queue_status` does, reads the members'
  statuses through the inbox, and answers `{ group_id, rollup, members: [<status rows>] }` in group
  order; a refresh that could not be made is `refresh_error` in the answer, never hidden. A daemon
  with no GitHub inbox answers from the stored record alone — the recorded `pr_status` phases, waves
  and binding needs, the roll-up folded from those rows — the way `work_queue_status` degrades.
- The blocking GitHub and store accesses run on the blocking pool, as the other stack tools' arms
  do.

Acceptance: `tests/work_group_tools_acceptance.rs` — grouping a registered stack by its number
adopts its PRs bottom first reusing the item that already holds one, and `work_group_status`
returns the roll-up and the members in group order over a stand-in GitHub.
