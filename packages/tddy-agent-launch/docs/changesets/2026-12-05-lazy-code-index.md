# 2026-12-05 — The worktree observer port is removed

**Type:** Fix

`session_worktree_observer.rs` (`SessionWorktreeObserver`, `announce_worktree_ready`), the `LaunchSessions`
`worktree_observer` field and both `announce_worktree_ready` call sites are removed.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
