# 2026-12-26 — The tmux and sshd suites run under Bazel

**Type:** Architecture

The seven suites that start `tmux`, `sshd` or the OpenSSH tools are Bazel targets tagged `host-tools`, run with `bazel test --config=host-tools` and by the `Bazel` check. None of the crate's test files is left out of Bazel.

Cross-package entry: [the capability tests under Bazel](../../../../docs/dev/changesets/2026-12-26-bazel-capability-tests.md).
