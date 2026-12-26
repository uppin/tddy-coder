# 2026-12-26 — The jail suites are Bazel targets

**Type:** Architecture

All the crate's test files are Bazel targets. The jailed ones are `cgroups` on Linux and `seatbelt` on macOS, the declared-tools jail is `host-tools`, and `sandbox_runner_stdio_acceptance` is a plain test with a work directory short enough for `AF_UNIX`.

Cross-package entry: [the capability tests under Bazel](../../../../docs/dev/changesets/2026-12-26-bazel-capability-tests.md).
