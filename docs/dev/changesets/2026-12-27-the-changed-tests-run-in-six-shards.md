# 2026-12-27 — The changed tests run in six shards

- `Test changed Rust code` is now up to six jobs at the same time (`scripts/bazel-test-shards.ts`). The required check
  `Rust tests` keeps its name and is green only when every shard is.
- The compile job lists the changed targets, one label a line, in the artifact `changed-targets` of the run.
- The shard of a test follows from its label alone. Each shard keeps its own test results, starting from those `master`
  has for the same shard.
