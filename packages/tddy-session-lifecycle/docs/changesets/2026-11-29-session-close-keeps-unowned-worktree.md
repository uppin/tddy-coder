# 2026-11-29 — A close removes only the worktree the daemon cut for the session

**Type:** Bug Fix

`svc_close_session` planned a session's own worktree for removal on a path-shape check
(`is_daemon_managed_worktree`: a `.worktrees` component in the path). A client-supplied
`repo_path` under `.worktrees` — an orchestrator's home — passed it, and the close force-removed a
worktree the daemon never cut for that session (session 01a222b8 over orchestrator 01a20f10's
home, 2026-11-28). The close now plans a removal only when the session's changeset records the
worktree as the daemon's cut for it
(`tddy_session_activity::session_deletion::records_its_own_worktree`), and never while another
session the daemon holds a live agent for records it as its own checkout (`LiveSessions::ids`
over the user's session records; the closing session never counts). `CloseContext` carries the
sessions base the guard reads the other records from.
