# 2026-11-29 — `DeleteWorktree` refuses every home worktree of the project

**Type:** Bug Fix

`project_home_lifecycle_tools.rs`: the `ProjectHomeLifecyclePort` method behind the
`DeleteWorktree` refusal changes from answering the project's one shared home worktree
(`project_home_worktree(project_id)`, compared by equality) to asking whether the path **is** a
home worktree of the project (`is_a_project_home_worktree(project_id, path)`) — the legacy shared
one, or any session's own under the project's home area. The shared-path equality could not name
the per-session homes, so a caller could have deleted another session's home worktree.
