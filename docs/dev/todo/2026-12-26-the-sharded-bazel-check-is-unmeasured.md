# 2026-12-26 — The sharded `Bazel` check is unmeasured, and its `master` job has never run

**Category:** Future enhancement
**Source:** [#1403](https://github.com/uppin/tddy-coder/pull/1403) (`#bazel-only-rust` 7/16)

## What is not known

`bazel.yml` runs as a selection, four shards, a release build and their sum. Its scripts are tested against a
stand-in `bazel`; these need real runs:

- the time of each shard and of `Bazel release build` on a full selection, and whether four is the right shard count;
- that `scripts/ci-status.sh` prints each `Bazel tests shard i/4` count, and `--failures` a failing Rust test's name;
- the `Bazel cache` job, which runs only on a `master` push: that `bazel build --nobuild //...` fetches all the shards
  and the release build read, that the trimmed cache is under its 4 GB ceiling, and that it is saved.

## Why deferred

No pull request run can exercise the last one, and the others take a full run that had not happened when the change
was wrapped.

## What would close it

Read the first full pull request run and the first `master` run; set the shard `matrix` from the times and write the
numbers into [ci.md § Bazel check](../guides/ci.md#bazel-check). A download in a shard's log that a restored cache
should have held means the fetch in `Bazel cache` is incomplete.
