# 2026-12-26 — Every real-binary suite runs under Bazel

**Type:** Architecture

All the crate's test files are Bazel targets. The real-binary suites are tagged `host-root`: they check ownership up to a root-owned `/`, run as the caller, outside Bazel's sandbox.

Cross-package entry: [the capability tests under Bazel](../../../../docs/dev/changesets/2026-12-26-bazel-capability-tests.md).
