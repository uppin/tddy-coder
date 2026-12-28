# 2026-12-28 — A pull request's cache entry holds only what `master`'s does not

- Each run of a pull request saved a full copy of what it used of `master`'s entry: 1.08 GB for the compile job, of
  which its own actions were 69 of 4,380, and up to 0.83, 0.28 and 0.33 GB for the release build, the rigs and the web
  tests. Three such pull requests and `master` passed GitHub's 10 GB, so entries were deleted and their runs compiled
  again. Now a pull request's entry leaves out what the entry of `master` holds that the run started from.
- It is still the sum of all its runs, failed ones included (`scripts/bazel-results-cache.test.ts`).
- The jobs after a build restore both entries. If a push to `master` has replaced the one they need and it is gone, they
  take the newest and compile the rest. The clean-up keeps a replaced entry of `master` while a pull request's run that
  may need it is going.
