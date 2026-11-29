# 2026-11-29 — Session close and delete remove only the worktree the daemon cut for the session; each home session owns its worktree

- Closing a session (the sessions drawer's ×) no longer removes a worktree the session did not
  create: the close plans a removal only for a worktree the session's changeset records as the one
  the daemon cut for it, and never while another session the daemon holds a live agent for still
  works in it. A session started against a client-supplied `repo_path` — an arbitrary checkout, or
  another session's or a project's home worktree — keeps that checkout through its close.
  `DeleteSession` applies the same ownership rule to its worktree removal.
- A project-home or orchestrator session is placed in its **own** home worktree: a detached
  checkout of the project at its trunk ref, under
  `<worktrees root>/<project_id>/homes/<session_id>`, instead of the one shared
  `<project_id>/home` that let one session's close destroy every other home session's checkout.
  `RefreshHome` acts on the caller's own worktree, so refreshing one orchestrator's home no longer
  moves another's. A session's own home worktree is removed when that session is deleted.
- A home or orchestrator session placed before per-session homes — its record names the legacy
  shared home — migrates to its own worktree when it is resumed: the worktree is ensured at the
  trunk, its records are rewritten to name it, and it resumes there. The shared home is no longer
  created; an operator clears a leftover one with `git worktree remove`.
- `DeleteWorktree` refuses every home worktree of the project — the legacy shared one and any
  session's own — whoever calls.
