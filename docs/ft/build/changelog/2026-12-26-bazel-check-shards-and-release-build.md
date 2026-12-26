# 2026-12-26 — The `Bazel` check names failing Rust tests and builds the release configuration

**Type:** Feature (build infrastructure)
**PR:** [#1403](https://github.com/uppin/tddy-coder/pull/1403) · **Branch:** `feature/bazel-only-rust/bazel-test-shards`

- **Shards:** the check builds and tests what a pull request reaches in four parallel jobs; `Bazel` passes only when
  every one of them does.
- **Test names:** each shard reports one case per Rust test, so `scripts/ci-status.sh --failures` can name what failed.
- **Release build:** the affected libraries and binaries are also built with `-c opt`, so code that breaks only in a
  release build fails the pull request.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/ci.md`](../../../dev/guides/ci.md).
