# 2026-12-26 — Nothing typed is asked of a loading rust-analyzer

**Type:** Fix

- A move started on a cold server waits for the load instead of surveying no callers from an empty outline.
- Hover, rename, code actions, references, semantic tokens and pull diagnostics are held while the server says it is
  loading (`backends/rust/loading.rs`). The waits are bounded by the loading silence and end when the server exits.
- Documents that are not on disk are closed once the server has loaded.
- rust-analyzer is started with cache priming off.
- The live suites run under Bazel with a pinned rust-analyzer.

See [readiness-and-gates.md](../readiness-and-gates.md). Cross-package entry:
[2026-12-26-bazel-only-rust-rust-analyzer-tests.md](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-rust-analyzer-tests.md).
