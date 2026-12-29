# 2026-12-29 — The cache entry of a run that is still going is kept

**Type:** Fix

- `scripts/bazel-cache.ts results-retention` keeps an entry of compiled results while the run that saved it is going,
  also when a newer entry replaced it. The clean-up above 8.5 GB does the same for entries of `master`.
- Without it, two runs of `master` at a time broke each other. The run of `05591cb11` compiled at 02:52, the run of the
  commit before it at 02:57, and at 02:58 the clean-up of a pull request deleted the first one's entry as replaced.
  Its test and lint jobs then failed with "Failed to restore cache entry". Nothing had been tested or linted.
- Pushes to `master` follow one another since `05591cb11`. These two overlapped because that commit renamed the
  group that orders them. A run started by hand on `master` can still overlap with one of a push.
