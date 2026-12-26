# 2026-12-26 — The daemon collects its host's Bazel caches every hour

`RuntimeTasks::spawn` starts `tddy_worktree_service::bazel_cache::collect_periodically` with the other
background loops. Wiring only; the first collection is an hour after the start.

Full scope: [`2026-12-26-worktree-bazel-cache-cleanup.md`](../../../../docs/dev/changesets/2026-12-26-worktree-bazel-cache-cleanup.md).
