# 2026-12-28 — A newer commit on `master` takes over from the one being tested

**Type:** CI

- `master` runs no longer queue: a push starts its run at once (a group of its own run), compiles after the run before it, and each of its shards cancels the older run's same shard, whose results are kept. Pull requests and manual runs keep one group per branch.
- The compile job is never cancelled on `master` — only a finished one saves the cache — and GitHub keeps only the newest waiting one.
- A red check on `master` says which commits it can be about: the summary names the range from the last commit whose own run passed and lists it. A run whose shards were taken over passes its checks with a notice when `master` has moved on.
- Pinned by `scripts/superseded-master-ci.test.ts`.
