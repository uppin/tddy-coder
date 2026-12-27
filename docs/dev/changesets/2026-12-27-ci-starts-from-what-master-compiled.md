# 2026-12-27 — CI starts from what `master` compiled last

- `Compile changed Rust code` restores the newest cache entry that a push to `master` left, and in a pull request
  also that of its own run before. It compiles only what neither holds, our own crates included.
- A push to `master` compiles everything, so that its entry is whole. Its lint and tests still cover the change alone.
- A run saves only what it used: `DELETE /unused` of `scripts/bazel-results-cache.ts` drops the rest.
