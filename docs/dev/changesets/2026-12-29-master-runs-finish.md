# 2026-12-29 — A run on `master` that has started finishes

**Type:** Fix

- A push to `master` cancels no run in progress, in any workflow. `ci.yml` cancelled the whole older run, and in
  `bazel.yml` each test and lint shard of a newer commit cancelled the older run's same shard. While commits landed faster
  than the shards finished, `master` had no complete result.
- A newer commit waits for the run in progress. Of the commits that wait GitHub keeps the newest, whose run covers the ones
  it replaced: `bazel.yml` selects from the last commit whose own run passed.
- A job of a `master` run that ends as cancelled makes its check red, because only its time limit can have cancelled it.
  Before, that was red on the newest commit only.
- A manual run on `master` and a push to it no longer share a group in `ci.yml`, so neither cancels the other.
- Pinned for all four workflows by `scripts/superseded-master-ci.test.ts`. This replaces the rule of
  *A newer commit on `master` takes over from the one being tested* (2026-12-28).
