# 2026-12-26 — The ripgrep and ssh suites run under Bazel

**Type:** Architecture

`grep_context_acceptance`, `search_window_engine` and `remote_shell_exec_acceptance` are Bazel targets tagged `host-tools`. `remote_shell_exec_acceptance` makes its own stand-in target behind OpenSSH's port.

Cross-package entry: [the capability tests under Bazel](../../../../docs/dev/changesets/2026-12-26-bazel-capability-tests.md).
