# 2026-11-29 — Per-session home worktrees

**Type:** Bug Fix

`home_worktree.rs` gains the per-session home: `session_home_worktree_path`
(`<worktrees_root>/<project_id>/homes/<session_id>`, `session_home_worktrees_root` for the area)
and `ensure_session_home_worktree` — a detached checkout of the project at its trunk ref, cut for
one project-home or orchestrator session alone, returned untouched when present. The shared
`home_worktree_path` (`<project_id>/home`) is the legacy state nothing creates any more, which a
resumed session migrates out of and `DeleteWorktree` still refuses. The shared ensure
(`ensure_home_worktree`) is refactored onto the same `ensure_detached_worktree_at` the per-session
ensure runs.
