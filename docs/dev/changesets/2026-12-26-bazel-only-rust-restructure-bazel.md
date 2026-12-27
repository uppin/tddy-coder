# 2026-12-26 — Restructures and the code index build a Bazel workspace with Bazel

**Type:** Feature

**Problem.** `tddy-tools restructure` proved every move with `cargo check`, and rust-analyzer learnt the
project from `cargo metadata`. Both would have kept building this repository's Rust with cargo once Bazel
is what builds it.

**Change.** A root with a `MODULE.bazel` is a Bazel workspace; any other is a cargo workspace and behaves
as it did. Neither build system stands in for the other.

- **`tddy-code-restructuring`**: `rust_build::RustBuild`; the compile gate and tidy build
  `//<dir>/...` and read rustc's json; crate moves declare in `BUILD.bazel` what they declare in
  `Cargo.toml`; rust-analyzer is given rules_rust's project and no cargo to run, and is given it again
  between operations that change what is built.
- **`tddy-index-daemon`**: a Bazel root is served; a build file change replaces its server, except under a
  running operation; a request in flight on a replaced server fails saying so.
- **`tddy-lsp`**: a launch may make its settings per root, and a running server can be told them again.
- **Also fixed**: a plan operation following a `move_test_binary_to_crate` failed reading the moved file's
  old path, in any workspace.

**Measured.** A `rename_symbol` on this repository through a Bazel-built `tddy-tools`: 67 s, three
`bazel build`s, an index of 2865 crates, no cargo (a `cargo` tripwire first on `PATH` was never run).

**Left open:**
[`rename_symbol` with an `items` anchor](../todo/2026-12-26-rename-symbol-with-an-items-anchor-finds-no-references.md).

Docs: [rust-code-restructuring.md § Cargo and Bazel workspaces](../../ft/coder/rust-code-restructuring.md#cargo-and-bazel-workspaces),
[warm-code-intelligence-daemon.md](../../ft/coder/warm-code-intelligence-daemon.md),
[bazel-workspaces.md](../../../packages/tddy-code-restructuring/docs/bazel-workspaces.md).
