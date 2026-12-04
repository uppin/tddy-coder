# 2026-12-03 — The orchestrator prompt names the work item group tools

**Type:** Feature
**PR:** [#1107](https://github.com/uppin/tddy-coder/pull/1107) (`#pr-groups` 1/5)

`project_home_prompt.md`'s "Work the project's PR stacks" section gains a bullet: a multi-PR effort
is tracked as one group with `work_group_create`, `work_group_add_member`,
`work_group_remove_member`, `work_group_move_member` and `work_group_status` — the group item holds
GitHub stacks (members bottom first) plus free PRs, every member an ordinary work item, and the
group's status rolls up from its members (phase, member counts, checks summed over the members'
heads, each member needing attention). A PR number reuses the item that already holds it; a
registered GitHub stack number brings the whole stack, bottom first. The members are the units for
dependencies, waves, schedules and landing — a group carries no needs, schedule or PR of its own.
