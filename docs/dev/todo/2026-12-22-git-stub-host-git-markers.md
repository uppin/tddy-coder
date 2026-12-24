# 2026-12-22 — Tests that still run the host git until the stub grows

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 8/19 (`feature/bazel-rust-2/git-stub-local`, PR #1320) — run every test against a stub git

## Why it was deferred

The stub covers local repositories and worktrees. 1335 tests in 28 crates need more and carry `host_git_until(<node>)`, which lends them the host git for the test's duration (`grep -rn 'host_git_until("git-stub-' packages`):

| Node that removes the marker | Markers | What the tests need |
|---|---|---|
| `git-stub-remotes` (n11) | 1152 in 203 files | `remote`, `fetch`, `push`, `clone`, remote-tracking refs, `branch -r`, upstream tracking in `status` |
| `git-stub-diff` (n13, #1323) | **0 — closed by #1323** | Was: `diff`, `rev-list`, `check-ignore`, `read-tree`, patches and binary files in `log`/`show`/`commit`; the v2 index writer, `pack-refs`, `log --follow` and `count-objects`, all implemented there |
| `git-stub-merge` (n16, #1325) | **0 — closed by #1325** | Was: `merge`/`merge-tree --write-tree`/`merge --ff-only`, rebase, stash — all implemented there; the transitional helper is deleted and the guard is strict |

Also known: the stub refuses gitlinks in `add`, `@{...}` revisions (no reflog) and `commit` without `-m`.

## What would close it

- **git-stub-remotes** — add the commands in `packages/tddy-git-stub/src/commands/`, a scenario and a golden per behaviour (`record-goldens.sh`), then delete each marker and its TODO line; the guard
  `host_git_marker_guard` and a failing test tell which are left.
- **git-stub-diff** — done in #1323; its merge-verb discoveries moved to the `git-stub-merge` row above.
- **git-stub-merge** — done in #1325; no `host_git_until` marker remains anywhere.
- **Tests no longer on the host git on Bazel** — when the last marker is gone, `host_git_until` and the marker guard can be deleted.
