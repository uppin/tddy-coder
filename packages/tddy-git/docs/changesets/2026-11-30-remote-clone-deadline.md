# 2026-11-30 — A clone and a fetch on a target get hours, and never prompt

**Type:** Fix

`git clone` and `git -C <root> fetch --all` on a target run under `REMOTE_GIT_TRANSFER_DEADLINE`
(4 h) instead of the shell's 60 s default, as `GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git …`,
so a missing credential fails at once instead of waiting on `coder ssh`'s pty.
`remote_worktree_setup_budget(start_budget)` is the least a caller may wrap the whole setup in. Full
record: [`docs/dev/changesets/2026-11-30-remote-clone-deadline.md`](../../../../docs/dev/changesets/2026-11-30-remote-clone-deadline.md).
