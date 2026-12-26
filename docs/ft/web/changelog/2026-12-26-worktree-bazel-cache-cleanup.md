# 2026-12-26 — Clear and Delete worktree also free the worktree's Bazel output base

**Clear** and **Delete worktree** now delete the output base Bazel keeps for that worktree, 10–65 GB outside
the worktree itself, on the machine that holds it. So do session deletes and closes that remove a worktree.
A build that is still running is left alone.

Permanent docs: [session-worktree-inspector.md](../session-worktree-inspector.md) § *The worktree's Bazel output base*.
