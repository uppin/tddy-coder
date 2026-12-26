# 2026-12-26 — A removed or cleared worktree takes its Bazel output base with it

**Problem.** Bazel keeps an output base per workspace path, 10–65 GB each, outside the worktree, and nothing
deleted it when the worktree went. The disk cache all worktrees share was collected only by idle Bazel
servers. With agents building in parallel none was idle, and it reached 155 GB on a 255 GB host.

**Change.** One POSIX script holds the policy: `packages/tddy-worktree-service/src/bazel_cache_gc.sh`, linked as
`scripts/bazel-cache-gc.sh`, with `release <worktree>`, `sweep`, `trim`, `gc` and `watch`.

- **`tddy-worktree-service`**: the new `bazel_cache` module runs `release` after every remove and clean, in
  process or through the `RemoteShell` that reached the worktree.
- **`tddy-session-activity`**: so does the `remove_dir_all` fallback of a session delete.
- **`tddy-daemon`**: `RuntimeTasks::spawn` starts `bazel_cache::collect_periodically`, an hourly `gc`.
- **`.bazelrc`**: the disk cache is collected by age, 2 days; the 10 GB size cap is gone.
- **Skills**: `/yolo-streak` and `orchestrate-work` keep `watch` running while workers build; every
  documented `git worktree remove` is followed by `release`.

**Why a script and not Rust.** The host that filled its disk is a session target: no daemon, no tddy binary,
reached only through a shell. A script the daemon can send there and a skill can run there is one
implementation instead of two.

**What Bazel 9 does**, checked in a scratch workspace: `bazel --output_base=<dir> --noblock_for_lock shutdown`
exits 9 while the server builds, leaving the build alone, and stops an idle server from any directory, even
when its workspace is gone. Output bases hold read-only directories, which a plain `rm -rf` cannot empty.

**Left open:** [other accounts and unwatched targets](../todo/2026-12-26-bazel-cache-collection-misses-other-accounts-and-unwatched-targets.md).

Docs: [bazel.md § Keeping them from filling the disk](../guides/bazel.md#keeping-them-from-filling-the-disk),
[session-worktree-inspector.md](../../ft/web/session-worktree-inspector.md).
