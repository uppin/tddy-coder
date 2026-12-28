# 2026-12-27 — `test-worktree_loss` fails once under a parallel batch, passes on rerun

**Category:** Found during `#flat-api` 2/9; pre-existing on master
**Source:** [#1457](https://github.com/uppin/tddy-coder/pull/1457)

## What is wrong

`//packages/tddy-worktree-service:test-worktree_loss`
(`packages/tddy-worktree-service/tests/worktree_loss.rs`) failed once during #1457's
`[G]` stage, in a parallel batch, and passed on the rerun and in the full-suite rerun
(recorded in the PR's `## Decisions`). No assertion changed; the suite is otherwise green.

The suite's three `a_worktree_read_through_a_shell_…` tests hold two readers of **one**
worktree against each other: `read_target_worktree_loss(&LocalShell, …)` runs every git
command through `/bin/sh -c` (`tddy-remote-shell` `child::run_to_end`), while
`read_local_worktree_loss` runs the same commands as direct children — and asserts the two
answers are equal. The fixture makes that comparison inherently load-sensitive:

- Every shell-read command is bounded by `DEFAULT_EXEC_DEADLINE` (60 s,
  `packages/tddy-remote-shell/src/lib.rs`), the whole call, connect included. Under a
  parallel batch that forks many git processes and host-tools tests besides, a `git
  status --untracked-files=all` that waits on I/O or CPU can pass the deadline; the reader
  then reports `TimedOut` where the local read answered — the assertion fails with no
  product code involved.
- Each `git status` opportunistically refreshes and rewrites the worktree's `.git/index`
  (it takes `.git/index.lock` to do so). Two independent git processes reading one
  worktree — even run sequentially by the test — can interleave with a refresh from the
  other reader of the same fixture, and a `status` that hits the lock reports an error
  rather than the porcelain entries.

## Why #1457 did not cause it (and did not fix it here)

#1457 is a pure dependency-graph refactor. The test's transitive code paths —
`worktree_loss.rs`, `worktree_sync.rs`, `tddy-remote-shell`'s local transport — are
untouched by its diff, and grep finds no reference to `tddy_task*` in the test or in the
modules it compiles against. The symbols the PR moved (`TaskStatus`, the child-exit
channel, `IdleTimeoutTracker` → `tddy-task-idle`) are not reachable from
`test-worktree_loss`; `idle/src/lib.rs` is a 100 % rename of the old `src/idle.rs`. A
once-only failure that a rerun clears cannot come from a pure rename.

## What would close it

Make the shell-read comparison race-free: give the fixture's `ExecRequest`s a deadline
derived from a measured baseline (or no deadline in a local-shell test), and serialise the
two readers' index-refreshing `status` calls against each other (or copy the worktree
before the second read), so a loaded host cannot turn scheduling delay into a failed
assertion. Then confirm with a repeated parallel-batch run.
