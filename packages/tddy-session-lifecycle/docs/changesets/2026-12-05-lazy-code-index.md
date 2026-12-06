# 2026-12-05 — The worktree observer port is removed

**Type:** Fix

`SessionWorktreeObserver`, the `worktree_observer` field, `with_worktree_observer` and
`svc_worktree_observer_wiring.rs` are removed: the session-start code-index warm was the port's only
implementor.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
