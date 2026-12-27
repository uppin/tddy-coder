# 2026-12-26 — The live rust-analyzer tests run under Bazel

`bazel test` runs the restructure engine's suites that drive rust-analyzer. Bazel downloads rust-analyzer and the Rust
sources itself, pinned by SHA-256 to the workspace's Rust release, so the host needs neither.

See [build/bazel.md](../bazel.md).
