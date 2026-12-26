# 2026-12-26 — The `Bazel` check runs as shards, names each failing Rust test, and builds what master ships

**Type:** Architecture
**PR:** [#1403](https://github.com/uppin/tddy-coder/pull/1403) · **Branch:** `feature/bazel-only-rust/bazel-test-shards`
(`#bazel-only-rust` 7/16)

## Summary

`bazel.yml` is a selection job, four shards, a release build and `Bazel` as their sum, in place of one job. One
runner took 62 to 75 minutes for a full run and reported one line per target. The check also built the default
configuration only, while master ships `-c opt`: #1323 broke master's release build after every PR check had passed.

## Technical changes

- **`scripts/bazel-shards.ts`:** splits the selection by package, weighed by test targets, heaviest first to the
  lightest shard.
- **`scripts/bazel-junit.ts`:** turns `test.log`s into JUnit with a case per Rust test, and warns about a target that
  passed only on a retry. Each shard publishes `Bazel tests shard i/4`.
- **`scripts/bazel-release-check.sh`** and **`tools/release-canary`:** the selection's `build` lines with `-c opt`,
  after proving on a `manual` crate that builds by default and fails with `-c opt`.
- **`scripts/bazel-run.sh`:** Bazel the way the acceptance runner starts it, for scripts that call it themselves.
- **`Bazel cache`:** the one job that saves, on a `master` push, after `bazel build --nobuild //...`, so the trim keeps
  what every shard reads. A failed fetch saves nothing.
- **`.bazelrc`:** `test:ci --flaky_test_attempts=3`, matching the two retries of nextest's `ci` profile.
- **Selection:** the new scripts and the canary force a full build.
- **Unchanged:** `Rust tests` stays on nextest, and `Bazel` is not a required check.

## Docs

[ci.md § Bazel check](../guides/ci.md#bazel-check), [bazel.md § CI](../guides/bazel.md#ci),
[docs/ft/build/bazel.md](../../ft/build/bazel.md).

## Backlog

No entry is resolved. Added: *The sharded `Bazel` check is unmeasured*
(`2026-12-26-the-sharded-bazel-check-is-unmeasured`). Kept: the Linux sandbox gaps (`2026-12-24`, closes on a green
full run on Linux) and the Rust tests that flaked once (`2026-10-18`, Bazel now retries them as nextest does).
