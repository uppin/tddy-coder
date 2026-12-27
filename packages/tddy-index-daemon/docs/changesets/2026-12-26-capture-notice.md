# 2026-12-26 — `AnalyzeEvent.capture_notice`

**Type:** Feature

PR [#1406](https://github.com/uppin/tddy-coder/pull/1406). Cross-package entry:
[2026-12-26-coverage-capture-through-bazel.md](../../../../docs/dev/changesets/2026-12-26-coverage-capture-through-bazel.md).

`code_index.proto` gains `CaptureNotice`, field 7 of the `AnalyzeEvent` oneof: what a `Coverage` run does not run,
or runs outside its build system's sandbox. The daemon's console prints it as a `note:` line. A Bazel failure and a
failure of a harness or of the llvm tools are `FailedPrecondition`.
