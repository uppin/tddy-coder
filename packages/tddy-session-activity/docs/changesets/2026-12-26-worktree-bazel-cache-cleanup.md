# 2026-12-26 — The fallback worktree removal releases the Bazel output base too

When git cannot remove a deleted session's worktree and `remove_session_worktree` deletes the directory
itself, it now also calls `tddy_worktree_service::bazel_cache::release_on_this_host`. Test:
`bazel_cache_release_acceptance.rs`.

Full scope: [`2026-12-26-worktree-bazel-cache-cleanup.md`](../../../../docs/dev/changesets/2026-12-26-worktree-bazel-cache-cleanup.md).
