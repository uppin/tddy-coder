# 2026-11-29 — The `DeleteWorktree` guard knows every home worktree of the project

**Type:** Bug Fix

`exec_tool/project_home/lifecycle.rs`: `DaemonProjectHome` answers the
`ProjectHomeLifecyclePort`'s new `is_a_project_home_worktree(project_id, path)` — true for the
legacy shared home (`home_worktree_path`) and for anything under the project's per-session home
area (`session_home_worktrees_root`), each compared as spelled and through a canonicalize, since
the list's spelling of a path may differ from the worktree root's.
