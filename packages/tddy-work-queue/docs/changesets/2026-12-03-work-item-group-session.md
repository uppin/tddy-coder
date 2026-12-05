# 2026-12-03 — Work item group session

**Type:** Feature
**PR:** [#1111](https://github.com/uppin/tddy-coder/pull/1111) (`#pr-groups` 5/5)

`src/group_session.rs` implemented — what a group's one session starts on and reads, pure over the
queue (see [the cross-package entry](../../../../docs/dev/changesets/2026-12-03-work-item-group-session.md)):

- `first_unmerged_member(queue, group_id)` — the first member in group order that is neither
  merged/closed nor branchless; `None` when every member has merged (or none has a branch).
- `brief_members(queue, group_id, trunk)` — one `BriefMember` per member in group order; a
  member's base is its nearest unmerged parent's branch (walking past branchless unmerged
  parents), else the trunk; the phase its PR status's, else `planned`.
- `group_session_brief(...)` — the initial prompt: title and description, one line per member, the
  two tools, then the operator's prompt; unknown group ⇒ Err.

Acceptance: `tests/group_session_unit.rs` (4).
