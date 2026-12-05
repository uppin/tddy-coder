# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

The group-session legs and their serving (see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)):

- `exec_tool/work_item_git_tools/group_legs/` (a directory module): `mod.rs` — the arguments, the
  dispatch, and the shared worktree-holder helpers (a worktree is the branch's only when its HEAD
  is on the branch, and a holder is a live session other than the caller); `ports.rs` — the two
  late-bound ports, each with one production impl: `GroupSessionStarts` (the caller's project-home
  start, attachable for a recording double) and `WorktreeFreeSpace` (the host's `df -Pk`);
  `spawn_leg.rs` — preflight (group here, a member left to start on, no live group session, no
  live member session holding the worktree the session would adopt), then start-and-record (the
  brief, the caller's own type/model as defaults, the ≤120 s poll, `session_id` recorded on the
  group); `member_worktree_leg.rs` — the access rule first, then the holder check, the disk gate
  (`LOW_FREE_SPACE_BYTES`), and reuse-or-create under `spawn_blocking`.
- Routing: `run_locally` serves `work_group_spawn_session` and `work_group_member_worktree` ahead
  of the stack-tool dispatcher (the spawn parses as a stack tool but runs through the start port);
  `run_group_session_tool` returns `Ok(None)` for any other tool. A call naming another host's
  queue forwards whole; a caller held on another host is served through
  `serve_group_session_tool_for_caller_held_elsewhere`.
- Admission: the spawn's caller must own the addressed queue (an explicit check, not
  `is_stack_tool_offered_to`); the member-worktree tool's only rule is the tool engine's access
  rule — the queue owner is not served it (a guard test pins that).
- `ListExecTools`: `session_tool_catalog` answers through
  `caller_records::with_work_and_group_session_tools_offered_to`, so a group's session is offered
  `work_group_member_worktree` from the records.
- `git_work.rs`: `project_default_branch` extracted from `GitEnv::default_branch` (the same
  resolution) so the spawn's brief resolves its members' bases against the trunk.
- New in-workspace dependency: `tddy-git` (the worktree helpers).

Acceptance: `tests/work_group_session_acceptance.rs` (7 — a recording start double, a fixed
free-space reading, real `git worktree`s); `work_item_git_tools_acceptance` (12),
`stack_plan_tools_acceptance` (20), `project_home_session_tools_acceptance` (10) unchanged-green.
