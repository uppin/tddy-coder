# 2026-12-26 — Bazel workspaces are checked, edited and described with Bazel

**Type:** Feature

In a workspace with a `MODULE.bazel`: the compile gates and the tidy run `bazel build //<dir>/...` and read
rustc's own diagnostics; each written file no target compiles is named; a cross-crate move declares its
dependencies in `BUILD.bazel`, refuses a test binary the origin's build file names and notes the settings
it cannot carry; rust-analyzer is given rules_rust's project, again after an operation that changes what
is built. Records of projected renames are applied after the changes listed with them, so an operation
after a test-binary move reads the moved file where it is.

Code issues re-measured, none closed: `oversized-file-runner-store-run` (504 → 504),
`oversized-file-backends-rust` (2,929 → 2,927 to the first inline test module),
`duplication-compile-gate-baseline-packages-moves-files-across-crates` (2 copies).

Reference: [bazel-workspaces.md](../bazel-workspaces.md).
