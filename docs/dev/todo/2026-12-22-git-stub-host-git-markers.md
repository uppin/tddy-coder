# 2026-12-22 — Tests that still run the host git until the stub grows

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 8/19 (`feature/bazel-rust-2/git-stub-local`, PR #1320) — run every test against a stub git

## Why it was deferred

The stub covers local repositories and worktrees. 1336 tests in 28 crates need more and carry `host_git_until(<node>)`, which lends them the host git for the test's duration (`grep -rn 'host_git_until("git-stub-' packages`):

| Node that removes the marker | Markers | What the tests need |
|---|---|---|
| `git-stub-remotes` (n11) | 1152 in 203 files | `remote`, `fetch`, `push`, `clone`, remote-tracking refs, `branch -r`, upstream tracking in `status` |
| `git-stub-diff` (n13) | 171 in 34 files | `diff`, `rev-list`, `check-ignore`, `read-tree`, patches and binary files in `log`/`show`/`commit` |
| `git-stub-merge` (n16) | 4 in 3 files | `merge` with a conflict, `merge --abort`, unmerged index entries |
| `git-stub-local` | 9 in 5 files | `pack-refs` (and reading `packed-refs`); `count-objects`; and three tests CI showed failing on the stub whose cause was not diagnosed (no local run was possible): `tddy-code-restructuring` `apply::tests::{records_a_move_as_a_git_rename,keeps_history_reachable_from_a_moved_file}` and `wait_heartbeat_acceptance::a_cargo_check_that_does_not_finish_is_narrated_with_its_pid`. Related and diagnosed: cargo (libgit2) fails on a stub-made repository with "Shared index checksum mismatch" because the stub's index is a text format — `move_fidelity_acceptance` doc-link tests and `spawn_record_acceptance::a_cancelled_compile_gate…` carry a `git-stub-local` marker for it; the fix is a git-compatible index (v2) writer in the stub, which also lets cargo and any libgit2 user run on stub repositories First step of the node: run them against the stub and file what each needs |

Also known: the stub refuses gitlinks in `add`, `@{...}` revisions (no reflog) and `commit` without `-m`.

## What would close it

- **git-stub-remotes** — add the commands in `packages/tddy-git-stub/src/commands/`, a scenario and a golden per behaviour (`record-goldens.sh`), then delete each marker and its TODO line; the guard
  `host_git_marker_guard` and a failing test tell which are left.
- **git-stub-diff** — the same for the diff family.
- **git-stub-local** — write and read `packed-refs` in the stub's ref code and add `pack-refs`; or drop the two pack-refs tests' dependence on the command.
- **Tests no longer on the host git on Bazel** — when the last marker is gone, `host_git_until` and the marker guard can be deleted.
