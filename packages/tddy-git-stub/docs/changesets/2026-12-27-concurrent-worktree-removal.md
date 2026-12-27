# 2026-12-27 — Concurrent worktree removal

**Type:** Bug Fix

Two worktrees of one repository can be removed at the same time with the tests' stand-in `git`, as
they can with real git. `git worktree remove` failed with `No such file or directory` when another
git's `worktree prune` had dropped the registration meanwhile. A registration that is already gone
now counts as removed; every other error still fails the command.

Two closes' commands at once on one repository: 4 of 4,000 closes failed before, 0 of 8,000 after,
and 0 of 4,000 with git 2.43.0. This is the likely cause of the close test that failed in Bazel run
52028778346; that log does not show the close's own error.
