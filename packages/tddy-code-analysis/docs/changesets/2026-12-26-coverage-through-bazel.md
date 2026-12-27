# 2026-12-26 — Harnesses from cargo or Bazel

**Type:** Feature

PR [#1406](https://github.com/uppin/tddy-coder/pull/1406). Cross-package entry:
[2026-12-26-coverage-capture-through-bazel.md](../../../../docs/dev/changesets/2026-12-26-coverage-capture-through-bazel.md).

- `harness_source`: `HarnessSource::for_crate` chooses by the crate's files. `bazel.rs` queries, builds and
  describes the package's `rust_test` targets and runs each from its runfiles with the environment `bazel test`
  gives it; `cargo.rs` is the cargo build. Listing and running tests is shared.
- A capture names ignored, failed and unrun tests, and keeps them in `capture-notes.json` for the report. A test
  that writes no profile stops the capture by name.
- `coverage/export.rs` holds the `llvm-profdata` and `llvm-cov` half of the capture.
- Code issue closed: `oversized-file-coverage`. `coverage.rs` was 785 production lines at first record and is 377,
  under the 500 budget.
