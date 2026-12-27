# 2026-12-26 — `Warm` searches the symbols before it says ready

**Type:** Fix

A warm of a Rust root asks rust-analyzer for the workspace's symbols and its dependencies', so the first reference
search does not compute them. A warm that fails names the search, or how the server ended.

See [code-index-service.md](../code-index-service.md). Cross-package entry:
[2026-12-26-bazel-only-rust-rust-analyzer-tests.md](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-rust-analyzer-tests.md).
