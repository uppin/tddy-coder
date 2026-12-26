# 2026-12-26 — A removed or cleared worktree takes its Bazel output base with it

- New module `bazel_cache` and script `src/bazel_cache_gc.sh` (`release`, `sweep`, `trim`, `gc`, `watch`).
- Every remove and clean in `worktrees.rs` and `target_worktrees.rs` releases the worktree's output base
  where the worktree was; a worktree left intact keeps it, and a failed release never fails the removal.
- `remove_session_worktree_via_shell` now wraps the private `remove_worktree_or_leave_it`.
- Tests: `bazel_cache_gc_acceptance.rs` (the script over a temporary home with stand-ins for `bazel`, `ps`,
  `df` and `sleep`), `bazel_cache_release_acceptance.rs`, and five unit tests in `target_worktrees.rs`.

Full scope: [`2026-12-26-worktree-bazel-cache-cleanup.md`](../../../../docs/dev/changesets/2026-12-26-worktree-bazel-cache-cleanup.md).
