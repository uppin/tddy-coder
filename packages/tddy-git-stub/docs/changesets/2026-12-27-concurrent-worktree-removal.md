# 2026-12-27 — Concurrent worktree removal

**Type:** Bug Fix

Two closes of one repository can now run side by side against the tests' stand-in `git`, as they
can with real git: `git worktree remove --force` treated a registration that another git's
`worktree prune` had dropped meanwhile as a `No such file or directory` failure, so the first of two
closes running together did not end ok (Bazel run 52028778346, shard 2/4). A registration that is
already gone now counts as removed; every other error still fails the command. The stand-in failed
4 of 4,000 concurrent closes this way before the fix; git 2.43.0 failed none.
