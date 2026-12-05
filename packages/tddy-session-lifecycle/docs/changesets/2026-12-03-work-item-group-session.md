# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

The jail's `ListExecTools` offers a session the same work tools the daemon offers it: the wiring
answers through `caller_records::with_work_and_group_session_tools_offered_to`, which appends the
group-session family from the records — a session is offered `work_group_member_worktree` when a
queue of its project records it as a group's session (see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)).
`with_work_tools_offered_to` and its signature are unchanged; the unreadable-record refusal is
preserved.
