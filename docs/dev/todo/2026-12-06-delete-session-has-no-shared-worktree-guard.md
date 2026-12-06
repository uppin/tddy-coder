# 2026-12-06 — DeleteSession has no "another live session works in it" guard

**Category:** Future enhancement

The close path refuses to remove the session's own worktree when another live session records it
as its checkout (`close_plan.rs`, `another_live_session_works_in`) — the guard that makes
deliberately shared worktrees survivable. `delete_session_directory`
(`tddy-session-activity/session_deletion.rs`) removes the recorded worktree with no such check, so
a delete of the session that *cut* a worktree removes it under any session sharing it.

After the 2026-12-06 reuse-ownership fix a sharing session never records a reused worktree as its
own, so the sharer's own delete no longer removes it — but the owner's delete still can.

What closing it takes: thread live-session knowledge into `delete_session_directory` (its callers:
`delete_session_as`, the jailed-checkout teardowns, Telegram deletes) and apply the same guard the
close plan applies, refusing or delegating to a close-style preview when the worktree is shared.
