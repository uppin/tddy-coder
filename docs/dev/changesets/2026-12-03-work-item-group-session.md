# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

A group owns one session over all its PRs. `work_group_spawn_session` starts it on the first
unmerged member's branch and records it as the group's `session_id`; `work_group_member_worktree`
— the group-session-only family (`tddy_tool_engine::work_group_session_tools`, kept out of queue
access) — answers a member's worktree, reused or created, behind the holder check and the
free-space gate. See [the product changelog entry](../../ft/coder/changelog/2026-12-03-work-item-group-session.md)
and [pr-stacking.md § Work item groups](../../ft/coder/pr-stacking.md#work-item-groups).

Per package (each has its own entry below the cross-package one):

- **tddy-tool-engine** — `work_group_session_tools.rs`'s four pure pieces implemented
  (`groups_led_by`, the offering rule, `member_worktree_branch` with its four refusals,
  `disk_allows_a_worktree`); `work_group_op_of` gained the `SpawnSession` arm and `StackToolArgs`
  the `session_type`/`model`/`prompt` fields.
- **tddy-work-queue** — `group_session.rs` implemented: `first_unmerged_member`, `brief_members`
  (bases resolved against the trunk through the nearest unmerged parent), `group_session_brief`.
- **tddy-daemon-rpc** — `exec_tool/work_item_git_tools/group_legs/` (a directory module: `mod.rs`
  dispatch and the shared worktree-holder helpers, `ports.rs` the two late-bound ports,
  `spawn_leg.rs`, `member_worktree_leg.rs`). The spawn runs through the late-bound
  `GroupSessionStarts` port (production impl: the caller's project-home start), the disk gate
  through `WorktreeFreeSpace` (production impl: the host's `df -Pk`). `run_locally` serves the two
  tool names ahead of the stack-tool dispatcher; the spawn's admission is an explicit queue-owner
  check, the member-worktree tool's only rule is the tool engine's access rule (the owner is not
  served it). Gains the in-workspace dependency `tddy-git`. Reuse is pinned to a worktree actually
  checked out on the branch (`worktree_path_for_branch` alone matches another session's worktree
  that merely sits at the branch's tip); a new worktree is named after the member's branch, so a
  second call resolves the same path.
- **tddy-tools** — the stdio server dispatches the family to the daemon and admits it.
- **tddy-session-lifecycle** — the jail's `ListExecTools` offers the same list the daemon offers:
  `caller_records::with_work_and_group_session_tools_offered_to` appends the family from the
  records (a session is offered it when a queue's group records the session as its own);
  `with_work_tools_offered_to` and its signature unchanged.
- **tddy-workqueue-web** — `groupSessionStart.ts` (`groupSessionInitialValues`,
  `startGroupSessionBlocker`), the row's Start group session control and live-session chip, and
  the `WorkItemList`/`WorkQueueView` wiring (the start form pre-filled for a group; blockers from
  the `isActive` liveness the session list carries).
- **tddy-storybook** — the three group-session stories render the new row props.

Acceptance: `tests/work_group_session_access.rs` (tool engine, 5), `tests/group_session_unit.rs`
(work queue, 4), `tests/work_group_session_acceptance.rs` (daemon, 7 — the start is a recording
double, the free space a fixed reading, the worktrees real `git worktree`s),
`groupSessionStart.test.ts` (4), `WorkItemGroupSessionAcceptance.cy.tsx` (3), the three stories.
