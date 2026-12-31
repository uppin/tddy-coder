# 2026-12-31 — A run keeps its cache entries when its pull request is merged meanwhile

**Type:** Fix

- `scripts/bazel-cache.ts results-retention` keeps the entries of a closed pull request or a deleted branch while the run
  that saved them is going. The next clean-up after the run deletes them.
- Without it a run could turn red after its pull request was merged: the clean-up deleted what its first job had built,
  and the later jobs failed with "Failed to restore cache entry". That happened to 4 runs (5 jobs) between 29 December 03:30 and
  31 December 18:16 UTC, one of them in the last two of those days. 890 runs restored something in that time.
- The rule of 29 December, that an entry of a run that is going stays, covered replaced entries only.
