# 2026-11-29 — A delete removes only the worktree the daemon cut for the session

**Type:** Bug Fix

`delete_session_directory`'s git-aware worktree removal ran for every session type that owns a
worktree and records one — a client-supplied `repo_path` that happens to sit under `.worktrees`
(another session's or a project's home worktree) included. The recorded worktree is now removed
only when the session's changeset records it as the daemon's cut for the session
(`records_its_own_worktree`); a changeset that cannot be read records nothing, and nothing is
removed on a record the decision cannot read. New unit tests cover the recorded, the
client-supplied and the other-worktree cases.
