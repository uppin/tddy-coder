# 2026-12-06 — A start never adopts a home checkout as its repo_path

**Type:** Bug Fix

`worktree_source.rs` gained `refuse_a_home_checkout_path`, and both placements that adopt a
client-supplied checkout as it is — a `workspace` session's `repo_path` placement and a CLI
harness session's `WorktreeSource::RepoPath` arm — run it before adopting: a start naming a
checkout under a project's home area (`<repo>/.worktrees/<project>/homes/<session_id>`, or the
legacy shared `<project>/home`) is refused `INVALID_ARGUMENT` naming the home and the session it
belongs to. A session is never placed in another session's home.

The refusal is keyed on the home layout, not on liveness: a home checkout exists to be one
session's own, so no start can adopt one whatever became of the session it was cut for.
