# 2026-11-29 — DeleteSession's worktree removal has no live-session guard

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-11-29-session-close-keeps-unowned-worktree.md

`delete_session_directory` (`tddy-session-activity`) removes a session's recorded worktree
git-aware once the session's changeset records it as the one the daemon cut for it
(`records_its_own_worktree`) — the same ownership rule a close applies. The close applies one
guard more: it never removes a worktree another session the daemon holds a live agent for records
as its own checkout (`svc_close_session`'s `another_live_session_works_in`). The delete path has
no such guard, because it is a synchronous filesystem routine while the live set is the daemon's
async snapshot — threading it through would mean reshaping `delete_session_directory` and every
caller (the daemon's `DeleteSession`, the Telegram controller, a failed split start's cleanup) in
the same change.

The window it leaves: deleting the session that cut a worktree while another session still works
in it (started with that worktree as its client-supplied `repo_path`) removes the worktree under
the squatter. The close — the drawer's ×, the path the bug report came through — guards it; the
trash bin does not yet.

To close it: resolve the live set before `delete_session_directory` runs and pass it in (or move
the worktree removal up into `delete_session_as`, which already holds the host), with an
acceptance test mirroring `a_close_keeps_a_worktree_another_live_session_works_in`.
