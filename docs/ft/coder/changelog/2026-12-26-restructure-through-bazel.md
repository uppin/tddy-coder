# 2026-12-26 — Restructuring and code navigation work in a Bazel workspace

- **`tddy-tools restructure` checks a Bazel workspace with Bazel.** In a repository with a `MODULE.bazel`,
  a run compiles the packages it touched with `bazel build`, keeps their `BUILD.bazel` dependencies in step
  with `Cargo.toml`, and runs no cargo. A file no Bazel target compiles is named as not checked.
- **rust-analyzer describes the workspace as Bazel builds it**, for restructuring and for the code index
  daemon's navigation.
- Cargo workspaces behave as before. A plan operation that follows a test-binary move now runs.

Reference: [rust-code-restructuring.md](../rust-code-restructuring.md#cargo-and-bazel-workspaces).
