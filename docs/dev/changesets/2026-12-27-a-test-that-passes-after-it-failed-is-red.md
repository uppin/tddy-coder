# 2026-12-27 — A test that passes with the inputs it failed with is red

- `Test changed Rust code` fails when a test passes with exactly the inputs it failed with in an earlier run of the pull
  request or of `master`. The error names the test and both runs. Before, that was a warning on a green check.
- Only a test Bazel reported as failed counts (`--failed-tests` of `scripts/bazel-changed.ts`). Before, every test
  without a result did, so a crash of Bazel would have made healthy tests look flaky.
