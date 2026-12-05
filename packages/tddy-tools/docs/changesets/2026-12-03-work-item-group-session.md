# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

The stdio server dispatches the group-session family to the daemon like the stack and git tools
(`is_work_group_session_tool` arm before the unknown-tool fall-through), and
`exec_tool_admission` registers `work_group_member_worktree` alongside the stack tools so a
group's own session may call it over stdio (see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)).
The daemon serves the member-worktree tool to the session the group records alone.
