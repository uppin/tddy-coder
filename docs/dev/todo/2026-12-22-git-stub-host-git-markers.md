# 2026-12-22 — Tests that still run the host git until the stub grows

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 8/19 (`feature/bazel-rust-2/git-stub-local`, PR #1320) — run every test against a stub git

## Why it was deferred

The stub covers local repositories and worktrees. 1335 tests in 28 crates need more and carry `host_git_until(<node>)`, which lends them the host git for the test's duration (`grep -rn 'host_git_until("git-stub-' packages`):

| Node that removes the marker | Markers | What the tests need |
|---|---|---|
| `git-stub-remotes` (n11) | 1152 in 203 files | `remote`, `fetch`, `push`, `clone`, remote-tracking refs, `branch -r`, upstream tracking in `status` |
| `git-stub-diff` (n13, #1323) | 179 in 38 files | `diff`, `rev-list`, `check-ignore`, `read-tree`, patches and binary files in `log`/`show`/`commit`; `log --follow` (rename detection across commits); `pack-refs` and reading `packed-refs`; `count-objects`; and a **git-compatible v2 index writer** — cargo (libgit2) fails on a stub-made repository with "Shared index checksum mismatch" because the stub's index is a text format, so every test that runs cargo in such a repository (`move_fidelity_acceptance` doc-link tests, `spawn_record_acceptance::a_cancelled_compile_gate…`, `wait_heartbeat_acceptance::a_cargo_check_that_does_not_finish…`) is marked for it. It fits #1323 because it is the index node: the writer is the index format's other half, and `diff --cached` reads the same file |
| `git-stub-merge` (n16, #1325) | 4 in 3 files | `merge` with a conflict, `merge --abort`, unmerged index entries |

Also known: the stub refuses gitlinks in `add`, `@{...}` revisions (no reflog) and `commit` without `-m`.

## What would close it

- **git-stub-remotes** — add the commands in `packages/tddy-git-stub/src/commands/`, a scenario and a golden per behaviour (`record-goldens.sh`), then delete each marker and its TODO line; the guard
  `host_git_marker_guard` and a failing test tell which are left.
- **git-stub-diff** — the same for the diff family, plus the v2 index writer, `pack-refs` and `log --follow`.
- **Tests no longer on the host git on Bazel** — when the last marker is gone, `host_git_until` and the marker guard can be deleted.
