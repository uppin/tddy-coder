# 2026-12-26 — `./test` and `./verify` run on Bazel

`./test` and `./verify` run Rust tests with Bazel and take cargo's arguments. They need bazelisk (or bazel) rather
than nix. A test name that matches nothing fails. Tests that need a host capability, and the files Bazel does not
build, are not in the run; `--test` naming one says so.

A worktree in snapshot mode refuses Bazel as it refuses cargo. Run `./snapshot-mode on` again in one that was
switched on earlier.

See [build/bazel.md](../bazel.md).
