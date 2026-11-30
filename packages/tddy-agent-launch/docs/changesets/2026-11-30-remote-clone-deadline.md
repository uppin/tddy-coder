# 2026-11-30 — A remote worktree setup is never wrapped shorter than the clone's deadline

**Type:** Fix

`remote_worktree_through` wrapped `setup_remote_worktree` in `start.timeout`
(`spawn_worker_request_timeout_secs`, default 300 s), which would cut a long first clone short. It
now uses `tddy_git::remote_worktree_setup_budget(start.timeout)`, at least the 4 h transfer deadline.
Full record: [`docs/dev/changesets/2026-11-30-remote-clone-deadline.md`](../../../../docs/dev/changesets/2026-11-30-remote-clone-deadline.md).
