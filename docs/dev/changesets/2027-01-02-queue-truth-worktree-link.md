# 2027-01-02 — An item shows its worktree, its size on disk and whether it can be cleaned (`#queue-truth` 10/12)

**Type:** Feature

`WorkItem.worktree` (`ItemWorktree`: host, path, size, measurement time, `WorktreeCleanup`) and the `worktree.state`
signal, kept by `QueueWorktreeSync` through the queue's door. The daemon reads the worktree on events only — a session
starting to live or ending, the worktree service removing, cleaning or restoring a checkout (the new `WorktreeChanges`
port), and once at daemon start — never on a timer. Cleanable only when clean and pushed. The view is the existing
signal chip. Packages: `tddy-changeset-format`, `tddy-work-queue`, `tddy-worktree-service`, `tddy-daemon`.

Gaps deferred to the backlog: a Coder-target session's worktree is not recorded, and a worktree's growth during a
session is unseen until the session ends. Product reference: [pr-stacking.md](../../ft/coder/pr-stacking.md).
