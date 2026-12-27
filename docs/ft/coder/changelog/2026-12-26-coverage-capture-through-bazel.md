# 2026-12-26 — `analyze coverage` captures a Bazel crate through Bazel

- **A crate with a `BUILD.bazel` in a Bazel workspace is captured through Bazel**, with no cargo and no nix shell:
  its `rust_test` targets, built with coverage instrumentation and run as `bazel test` runs them. Any other crate
  is captured through cargo.
- **What a capture does not run is named**: ignored tests, incompatible targets, tests a target's arguments filter
  out, and tests no target builds. The notes and the failed tests are kept in `capture-notes.json`, and
  `analyze report` repeats them.
- **Changed for every crate**: an ignored test is no longer recorded as passed; a failed test's line stays on the
  console and the summary counts the failures; a cargo harness runs from the package's directory, as under
  `cargo test`.

See [rust-code-analysis.md](../rust-code-analysis.md#coverage-capture).
