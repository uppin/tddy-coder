# 2026-12-28 — The lint of the changed code runs in six shards

- `Lint changed Rust code` is now up to six jobs at the same time, dealt like the tests: the shard of a target follows
  from its label alone, and each shard keeps its own results. The required check `Rust lint` keeps its name and is green
  only when every shard is.
- `scripts/bazel-test-shards.ts` is now `scripts/bazel-changed-shards.ts`, because it deals both.
