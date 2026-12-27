# 2026-12-26 — Capture per-test coverage through Bazel

**Type:** Feature

`#bazel-only-rust` 9/16, PR [#1406](https://github.com/uppin/tddy-coder/pull/1406). `tddy-tools analyze coverage`
takes its instrumented test harnesses from Bazel for a Bazel package and from cargo otherwise; a Bazel failure
never falls back to cargo.

- **`tddy-code-analysis`**: `harness_source` chooses the build system and holds both variants; `capture_notes`
  keeps what a capture did not run.
- **`tddy-index-daemon`**: `AnalyzeEvent.capture_notice` carries the notes to its clients.
- **`.bazelrc`**: the `coverage-harness` config instruments the package under analysis into an output tree of its
  own.
- **CI**: the Bazel shard that builds `tddy-tools` runs one real capture (`scripts/bazel-coverage-check.ts`).

**Why the harness binaries and not `bazel coverage`.** The report needs coverage per test, and `bazel coverage`
merges a target's tests into one lcov file.

**Left for later:** removing the cargo variant (`docs/dev/todo/2026-12-26-drop-cargo-takes-over-the-coverage-harness.md`).

Docs: [rust-code-analysis.md](../../ft/coder/rust-code-analysis.md), [ci.md § Bazel check](../guides/ci.md#bazel-check).
