# 2026-12-28 — The Bazel jobs that have a successor are deleted

- `bazel.yml` loses `Bazel selection`, the four `Bazel shard` jobs, `Bazel release build` and their sum
  `Rust tests (all shards)`, all switched off since 2026-12-27. With them go `scripts/bazel-shards.ts`,
  `scripts/bazel-release-check.sh`, `tools/release-canary/` and the `--out` mode of `scripts/bazel-affected.ts`.
- The selection and the shards are replaced by the jobs for the changed Rust code. The release build is replaced by the
  check `Release build` of `release-e2e.yml`.
- Without a successor: the real coverage capture (`scripts/bazel-coverage-check.ts`, run by hand; listed in
  `docs/dev/todo/2026-12-27-ci-runs-only-the-changed-rust-code.md`), and the `-c opt` build of code that is in no
  shipped binary.
