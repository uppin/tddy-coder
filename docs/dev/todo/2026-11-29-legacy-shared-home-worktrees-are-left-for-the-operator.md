# 2026-11-29 — A project's legacy shared home worktree is left for the operator to clear

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-11-29-session-close-keeps-unowned-worktree.md

Home and orchestrator sessions now each get their own detached home worktree
(`<worktrees root>/<project_id>/homes/<session_id>`); the shared
`<worktrees root>/<project_id>/home` is no longer created for new sessions, and a resumed session
that still records it migrates to its own. What nothing in the daemon removes is the shared home
itself once every session has migrated out of it: it is a linked worktree of the project's main
repository, and no session owns it — every ownership rule this change added (a close's, a delete's)
correctly leaves it alone.

So an upgrade leaves one directory behind per project that used the shared home. It holds no
session's work (a home worktree only ever fast-forwards; its dirt belongs to whichever session
still records it and migrates on its next resume). An operator clears the leftover with
`git worktree remove <worktrees root>/<project_id>/home` once no session's `.session.yaml` names
it any more.

A daemon-side sweep — at an ensure, say, after confirming no held session records the shared
path — would close this; it was deferred rather than added in passing because guessing what may
be removed is exactly the failure this changeset fixes.
