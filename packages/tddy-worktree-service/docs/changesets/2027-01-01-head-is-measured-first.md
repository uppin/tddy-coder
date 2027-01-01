# 2027-01-01 — A worktree's HEAD is measured first

**Type:** Bug Fix

The commands that measure a worktree share one time budget, and `git diff --numstat HEAD` ran before `git rev-parse
HEAD`. In a large checkout the diff could use up the budget, and the snapshot then had no `HEAD`. `HEAD` is now asked
for first.
